import { renderHook } from "vitest-browser-react/pure";
import { assert } from "vitest";
import { onTestFinished, test, vi } from "vitest";
import { mockIPC } from "@tauri-apps/api/mocks";
import { errorReporter } from "../../../apps/desktop/src/lib/errorReporting.ts";
import { AppResponseError, errorPresentation } from "../../../apps/desktop/src/lib/errors.ts";
import { projectEntryModelFixture } from "../application/fixtures/project-entry-model.ts";
import { projectEntryLifecycleActionsFixture, changeCreationDraftOwnerFixture } from "../application/fixtures/project-entry-actions.ts";
import { changeFixture, changeRuntimeFixture } from "../../fixtures/data/domain-data.ts";
import { projectProjectionFixture } from "../../fixtures/data/project-projection.ts";
import { useProjectEntryProjectActions as hook } from "../../../apps/desktop/src/features/projects/useProjectEntryProjectActions.tsx";
vi.mock("../../../apps/desktop/src/features/projects/useStoragePreparation.ts", () => ({ readProjectPreparation: async () => ({ status: "ready" }) }));
vi.mock("../../../apps/desktop/src/features/settings/useStartupRuntime.ts", () => ({ useStartupRuntime() {} }));

test("Draft branch confirmation protects cancellation, exact identity, duplicate submits and retry", async () => {
    let calls = 0, fail = false;
    let release: (() => void) | null = null;
    const project = { id: "p", name: "Project", sourcePath: "/fixture", sdablePath: "/fixture/.sdable", managementPath: "/fixture/.sdable", gitStatus: "existing" as const, available: true };
    const change = changeFixture({ id: "c", projectId: "p", stage: "Draft", revision: 3, destinationRef: "main" });
    const runtime = changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } });
    runtime.capabilities.editDraft = { status: "allowed" };
    const scope = Object.assign(projectEntryModelFixture({
      selectedProject: project, selectedProjectIdRef: { current: project.id }, selectedChange: change, changeRuntimeById: { c: runtime },
      newChangeTitle: "Title", newChangeDescription: "Preserved plan", newChangeDestinationRef: "init",
      draftEditSection: "targetRef", setError: value => { scope.error = value; },
      setDraftEditSection: value => { scope.draftEditSection = typeof value === "function" ? value(scope.draftEditSection) : value; },
      setNewChangeTitle: value => { scope.newChangeTitle = typeof value === "function" ? value(scope.newChangeTitle) : value; },
      setNewChangeDescription: value => { scope.newChangeDescription = typeof value === "function" ? value(scope.newChangeDescription) : value; },
      setNewChangeDestinationRef: value => { scope.newChangeDestinationRef = typeof value === "function" ? value(scope.newChangeDestinationRef) : value; },
      setNewChangeSpecKeys: value => { scope.newChangeSpecKeys = typeof value === "function" ? value(scope.newChangeSpecKeys) : value; },
      setNewChangePrincipleKeys: value => { scope.newChangePrincipleKeys = typeof value === "function" ? value(scope.newChangePrincipleKeys) : value; },
    }), projectEntryLifecycleActionsFixture(), changeCreationDraftOwnerFixture());
    const failure = { code: 40001, message: "save failed", data: { errorId: "draft-branch-save-failure" } };
    const reports: unknown[] = [];
    const dispose = errorReporter.subscribe(report => {
      if (report.error instanceof AppResponseError && report.error.data === failure.data) reports.push(report.error);
    });
    onTestFinished(dispose);
    localStorage.setItem("sdable.locale", "zh-CN");

    mockIPC(async (command, args) => {
      if (command === "get_project_projection") return projectProjectionFixture({ projectId: "p" });
      assert.equal(command, "update_change_draft");
      assert.ok(args && !Array.isArray(args) && !(args instanceof ArrayBuffer) && !(args instanceof Uint8Array));
      assert.equal(args.projectId, "p");
      assert.equal(args.changeId, "c");
      assert.equal(args.expectedRevision, 3);
      calls++;
      if (fail) throw failure;
      if (release !== null) await new Promise<void>(resolve => { release = resolve; });
      return change;
    });
    const editDraft = () => {
      scope.newChangeTitle = "Title"; scope.newChangeDescription = "Preserved plan";
      scope.newChangeDestinationRef = "init"; scope.draftEditSection = "targetRef";
    };
    const view = await renderHook(() => hook(scope));
    const render = async () => { await view.rerender(); return view.result.current; };
    await (await render()).saveDraftSection(); assert.equal(calls,0); assert.equal((await render()).branchConfirmation!.to,"init");
    (await render()).cancelBranchConfirmation(); assert.equal((await render()).branchConfirmation,null); assert.equal(calls,0);
    assert.equal(scope.draftEditSection, null); editDraft(); scope.newChangeDestinationRef="main"; await (await render()).saveDraftSection(); assert.equal(calls,0);
    assert.equal(scope.draftEditSection, null); editDraft();
    for (const changed of [{ ...change, revision: 4 }, { ...change, id: "other" }]) {
      await (await render()).saveDraftSection(); scope.selectedChange = changed;
      scope.changeRuntimeById.other = runtime;
      await (await render()).saveDraftSection(true); assert.equal(calls, 0); scope.selectedChange = change;
    }
    await (await render()).saveDraftSection(); scope.selectedProject={...project,id:"other-project"};
    await (await render()).saveDraftSection(true); assert.equal(calls,0); scope.selectedProject=project;
    await (await render()).saveDraftSection(); fail=true; await (await render()).saveDraftSection(true); assert.equal(calls,1); assert.equal(reports.length, 1);
    const reported = reports[0]; assert.ok(reported instanceof AppResponseError);
    assert.equal(reported.code, failure.code); assert.equal(reported.data, failure.data);
    assert.equal(errorPresentation(reported, "fallback").errorId, failure.data.errorId);
    assert.equal(scope.newChangeDescription, "Preserved plan"); assert.equal(scope.newChangeDestinationRef, "init"); assert.equal(scope.draftEditSection, "targetRef"); assert.equal((await render()).savingChange, false); assert.equal((await render()).branchConfirmation,null);
    fail=false; await (await render()).saveDraftSection(); release=()=>{};
    const pending=(await render()).saveDraftSection(true); await (await render()).saveDraftSection(true); await view.act(() => {}); assert.equal(calls,2);
    assert.ok(release); release(); await pending; assert.equal(reports.length, 1);
    assert.equal((await render()).branchConfirmation,null); assert.equal(scope.newChangeDescription, ""); assert.equal(scope.draftEditSection, null); assert.equal((await render()).savingChange, false);
});
