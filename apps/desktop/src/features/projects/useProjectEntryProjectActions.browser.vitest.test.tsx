import { cleanup, render, renderHook, type RenderHookResult } from "vitest-browser-react/pure";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { applicationStore } from "../../state/application/applicationStore";
import { projectScopes } from "../../lib/desktop";
import * as desktop from "../../lib/desktop";
import { useProjectEntryProjectActions } from "./useProjectEntryProjectActions";
import { projectEntryModelFixture } from "../../../../../quality/cases/application/fixtures/project-entry-model";
import { actionExecutionFixture, changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { emptyChangeCreationDraft, type ChangeCreationDraft } from "./changeCreationDraft";
import type { Project } from "../../types/project";
import type { Change } from "../../types/change";
import type { OpenSpecSpecDirectory, PrincipleRecord, OpenSpecRuntimeStatus } from "../../types/semantics";
import type { ProjectActionScope } from "./projectActionScope";
import { refreshProjectCatalog } from "./projectActionReads";
import { refreshRegisteredProjects } from "../../state/application/projectRegistry";
import { ipcArguments } from "../../../../../quality/fixtures/tauri/browser-ipc";
import { ActionExecutionDialog } from "../actions/ActionExecutionDialog";

vi.mock("../../lib/desktop", { spy: true });
function deferred<T>() {
  let resolve!: (value: T) => void, reject!: (reason: Error) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
let count = 0;
function project(id: string): Project { return { id, available: true, name: id, sourcePath: `/source/${id}`, managementPath: `/managed/${id}`, sdablePath: `/managed/${id}`, gitStatus: "existing" }; }
function openSpec(): OpenSpecSpecDirectory {
  return { specsRoot: "specs", entries: [] };
}
function harness() {
  const id = `project-actions-${++count}`;
  const target = projectScopes.scope(id), workspace = createWorkspaceStore();
  workspace.selectProject(id);
  const change = changeFixture({ id: "draft", projectId: id, stage: "Draft" });
  const runtime = changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } });
  runtime.capabilities.editDraft = { status: "allowed" };
  const model = projectEntryModelFixture({
    desktop: true, projectScope: target, selectedProject: project(id), selectedProjectIdRef: { current: id }, selectedChange: change,
    changeRuntimeById: { [change.id]: runtime }, newChangeTitle: "submitted", newChangeDescription: "description", draftEditSection: "title",
    setNewChangeTitle: value => { model.newChangeTitle = typeof value === "function" ? value(model.newChangeTitle) : value; },
    setNewChangeDescription: vi.fn(), setNewChangeDestinationRef: vi.fn(), setNewChangeSpecKeys: vi.fn(), setNewChangePrincipleKeys: vi.fn(),
    setDraftEditSection: value => { model.draftEditSection = typeof value === "function" ? value(model.draftEditSection) : value; },
    setSelectedChangeId: value => workspace.selectChange(id, value), setWorkspaceView: value => workspace.selectView(id, value),
    setChatSurface: Object.assign((value: Parameters<typeof workspace.selectChat>[1]) => workspace.selectChat(id, value), { current: () => workspace.read(id).chatSurface }),
    onProjectSelected: vi.fn(), pendingPath: "/original", pendingRebindProjectId: null,
    setPendingPath: value => { model.pendingPath = typeof value === "function" ? value(model.pendingPath) : value; },
    setPendingRebindProjectId: value => { model.pendingRebindProjectId = typeof value === "function" ? value(model.pendingRebindProjectId) : value; },
    setRemovalProject: vi.fn(), setChangeDeleteConfirmation: vi.fn(value => { model.changeDeleteConfirmation = typeof value === "function" ? value(model.changeDeleteConfirmation) : value; }), navigatePage: vi.fn(),
    principles: [], principleEditorKey: "new", principleTitleDraft: "submitted principle", principleContentDraft: "original content",
    setPrincipleEditorKey: vi.fn(), setPrincipleEditField: vi.fn(), setPrincipleTitleDraft: vi.fn(), setPrincipleContentDraft: vi.fn(), setPrincipleApplicationDraft: vi.fn(), setDeletingPrincipleKey: vi.fn(),
  });
  let draft: ChangeCreationDraft = { ...emptyChangeCreationDraft(), title: "new change", selectedServiceIds: ["web"] };
  const input = (): ProjectActionScope => ({ ...model, changeCreationDraft: draft,
    resetChangeCreationDraft: () => { draft = emptyChangeCreationDraft(); }, replaceChangeCreationDraft: value => { draft = value; },
    refreshExecutionReadiness: vi.fn(async () => {}), selectExecutionSession: vi.fn(), setExecutionUnreadyComponents: vi.fn(),
  });
  let view: RenderHookResult<ReturnType<typeof useProjectEntryProjectActions>, unknown> | undefined;
  async function render() {
    if (view) await view.rerender();
    else view = await renderHook(() => useProjectEntryProjectActions(input()));
    return view.result.current;
  }
  async function remount() {
    await view?.unmount();
    view = undefined;
    return render();
  }
  async function switchProject() {
    const next = project(`${id}-other`);
    model.selectedProject = next; model.projectScope = projectScopes.scope(next.id); model.selectedProjectIdRef.current = next.id;
    model.selectedChange = changeFixture({ id: "other", projectId: next.id, stage: "Draft" });
    workspace.selectProject(next.id); workspace.selectChange(next.id, "other");
    await render(); return next;
  }
  return { id, target, workspace, model, render, remount, switchProject, act(callback: () => unknown) { return view!.act(callback); }, getDraft: () => draft, setDraft: (value: ChangeCreationDraft) => { draft = value; } };
}
beforeEach(() => {
  localStorage.clear(); localStorage.setItem("sdable.locale", "zh-CN");
  applicationStore.setState(applicationStore.getInitialState(), true);
});
afterEach(async () => { await cleanup(); clearMocks(); vi.clearAllMocks(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

for (const owner of ["openSpec", "registry"] as const) {
  test.each(["success", "failure"] as const)(`${owner}: explicit refresh after physical %s settlement preserves the newer read`, async outcome => {
    const h = harness();
    const value = (revision: number) => owner === "openSpec" ? { ...openSpec(), specsRoot: String(revision) }
      : [project(`${h.id}-${revision}`)];
    const first = deferred<ReturnType<typeof value>>(), next = deferred<ReturnType<typeof value>>();
    const commandName = owner === "openSpec" ? "inspect_project_openspec" : "list_projects";
    let reads = 0;
    mockIPC(command => {
      expect(command).toBe(commandName);
      const result = ++reads === 1 ? first.promise : next.promise;
      return result;
    });
    if (owner === "openSpec") vi.spyOn(desktop, "inspectProjectOpenSpec").mockImplementation(() =>
      (++reads === 1 ? first.promise : next.promise) as Promise<OpenSpecSpecDirectory>);
    const refresh = () => owner === "openSpec" ? refreshProjectCatalog(h.target, "openSpec")
      : refreshRegisteredProjects();
    const reading = refresh().catch(() => {});
    await vi.waitUntil(() => reads === 1);
    if (outcome === "success") first.resolve(value(1)); else first.reject(new Error("old read failed"));
    let updating: Promise<unknown> | undefined;
    queueMicrotask(() => { updating = refresh().catch(() => {}); });
    await vi.waitUntil(() => reads === 2);
    const count = reads;
    next.resolve(value(2));
    await reading; await updating;
    expect(count).toBe(2);
    expect(owner === "openSpec" ? h.target.store.getState().openSpec?.specsRoot
      : applicationStore.getState().projects[0]?.id).toBe(owner === "registry" ? `${h.id}-2` : "2");
    expect(h.target.canRelease()).toBe(true);
    expect(h.model.onProjectSelected).not.toHaveBeenCalled();
  });
}

test("register receipt settles in A without clearing a newer folder or navigating away from B", async () => {
  const h = harness(), registration = deferred<Project>();
  mockIPC(command => { if (command === "register_project") return registration.promise; throw new Error(`Unexpected ${command}`); });
  const saving = (await h.render()).confirmManagement(); await h.act(() => {});
  h.model.pendingPath = "/newer"; const other = await h.switchProject();
  registration.resolve(project(h.id)); await saving;
  expect(applicationStore.getState().projects.map(item => item.id)).toEqual([h.id]);
  expect(h.model.pendingPath).toBe("/newer"); expect(h.model.onProjectSelected).not.toHaveBeenCalled();
  expect(h.workspace.store.getState().selectedProjectId).toBe(other.id);
});

test("refresh never reselects the closed-over Project and an older list cannot erase a registered receipt", async () => {
  const h = harness(), listing = deferred<Project[]>();
  let reads = 0;
  mockIPC(command => { if (command === "list_projects") return ++reads === 1 ? listing.promise : [project(h.id)]; if (command === "register_project") return project(h.id); throw new Error(`Unexpected ${command}`); });
  const reading = (await h.render()).refreshProjects(); await h.act(() => {});
  h.model.pendingPath = "/next"; await h.switchProject();
  await (await h.render()).confirmManagement();
  listing.resolve([]); await reading;
  expect(applicationStore.getState().projects.map(item => item.id)).toEqual([h.id]);
  expect(reads).toBe(2);
  expect(h.model.onProjectSelected).toHaveBeenCalledTimes(1);
});

for (const outcome of ["success", "failure"] as const) test(`Draft ${outcome} keeps newer inline input and settles only original P`, async () => {
  const h = harness(), update = deferred<Change>();
  mockIPC((command, payload) => {
    if (command === "update_change_draft") { expect((payload as { title: string }).title).toBe("submitted"); return update.promise; }
    throw new Error(`Unexpected ${command}`);
  });
  const saving = (await h.render()).saveDraftSection(); await h.act(() => {});
  h.model.newChangeTitle = "newer edit"; await h.render();
  if (outcome === "success") update.resolve(changeFixture({ id: "draft", projectId: h.id, stage: "Draft", revision: 2 })); else update.reject(new Error("write failed"));
  await saving;
  expect(h.model.newChangeTitle).toBe("newer edit"); expect(h.model.draftEditSection).toBe("title");
  const data = h.target.store.getState();
  expect(data.operations.tasks["draft:draft"]?.pending).toBe(false);
  if (outcome === "success") expect(data.operations.receipts["draft:draft"]?.kind).toBe("change");
  else expect(data.operations.tasks["draft:draft"]?.error).toBeDefined();
});


test("late Principle save publishes original project semantics and preserves another project's editor", async () => {
  const h = harness(), savingPrinciple = deferred<PrincipleRecord>();
  const saved: PrincipleRecord = { key: "global-rule", revision: 3, title: "saved", content: "saved content", application: "optional", scope: { kind: "global" } };
  mockIPC(command => { if (command === "create_principle") return savingPrinciple.promise; if (command === "list_project_principles") return [saved]; throw new Error(`Unexpected ${command}`); });
  const saving = (await h.render()).savePrinciple(); await h.act(() => {});
  const other = await h.switchProject(); h.model.principleTitleDraft = "B input"; await h.render();
  savingPrinciple.resolve(saved); await saving;
  expect(h.target.store.getState().principles).toEqual([saved]);
  expect(h.model.projectScope.store.getState().principles).toBeNull();
  expect(h.model.setPrincipleTitleDraft).not.toHaveBeenCalled();
  expect(h.workspace.store.getState().selectedProjectId).toBe(other.id);
});

test("late Delete success never closes B or starts a Project read", async () => {
  const h = harness(), deleting = deferred<void>();
  h.model.changeDeleteConfirmation = { change: h.model.selectedChange!, status: "confirming" };
  mockIPC(command => { if (command === "read_change_delete_impact") return null; if (command === "delete_change") return deleting.promise; throw new Error(`Unexpected ${command}`); });
  const saving = (await h.render()).deleteSelectedChange(h.model.selectedChange!, true); await h.act(() => {});
  const callsBefore = vi.mocked(h.model.setChangeDeleteConfirmation).mock.calls.length;
  const other = await h.switchProject(); deleting.resolve(); await saving;
  expect(h.model.setChangeDeleteConfirmation).toHaveBeenCalledTimes(callsBefore);
  expect(h.workspace.read(other.id).selectedChangeId).toBe("other");
  expect(h.target.store.getState().operations.receipts["delete:draft"]?.kind).toBe("deleted");
  expect(h.target.store.getState().operations.tasks["delete:draft"]?.error).toBeNull();
});

test("a newer Node selection survives an older failed probe and its finally", async () => {
  const h = harness(), probing = deferred<OpenSpecRuntimeStatus>(), selecting = deferred<OpenSpecRuntimeStatus>();
  mockIPC(command => { if (command === "probe_openspec_runtime") return probing.promise; if (command === "select_node_runtime") return selecting.promise; throw new Error(`Unexpected ${command}`); });
  const old = (await h.render()).refreshNodeRuntime(); await h.act(() => {}); const next = (await h.render()).changeNodeRuntime("/selected/node"); await h.act(() => {});
  probing.reject(new Error("old probe failed")); await old;
  expect(applicationStore.getState().runtimeBusy).toBe(true); expect(applicationStore.getState().runtimeSettingsError).toBeNull();
  const runtime = { cliAvailable: true, nodeSelection: "selected" } as OpenSpecRuntimeStatus;
  selecting.resolve(runtime); await next;
  expect(applicationStore.getState().runtime).toBe(runtime); expect(applicationStore.getState().runtimeBusy).toBe(false);
});

test("an explicit Draft retry retains failed input, then closes that same editor after save", async () => {
  const h = harness(); let writes = 0;
  mockIPC(command => {
    if (command === "update_change_draft") { if (++writes === 1) throw new Error("save rejected"); return changeFixture({ id: "draft", projectId: h.id, stage: "Draft", revision: 2 }); }
    throw new Error(`Unexpected ${command}`);
  });
  await (await h.render()).saveDraftSection();
  expect(h.model.newChangeTitle).toBe("submitted"); expect(h.model.draftEditSection).toBe("title");
  await (await h.render()).saveDraftSection();
  expect(writes).toBe(2); expect(h.model.newChangeTitle).toBe(""); expect(h.model.draftEditSection).toBeNull();
  const operations = h.target.store.getState().operations;
  expect(operations.tasks["draft:draft"]?.error).toBeNull(); expect(operations.receipts["draft:draft"]?.kind).toBe("change");
  expect(operations.tasks["refresh:projection"]).toBeUndefined();
});


test("removal settles the original registry entry without clearing a newer removal confirmation", async () => {
  const h = harness(), removing = deferred<Project>();
  const other = project(`${h.id}-next`);
  applicationStore.setState({ projects: [project(h.id), other] });
  h.model.removalProject = project(h.id);
  mockIPC(command => { if (command === "unregister_project") return removing.promise; throw new Error(`Unexpected ${command}`); });
  const request = (await h.render()).confirmRemoveManagement(); await h.act(() => {});
  h.model.removalProject = other; await h.render(); removing.resolve(project(h.id)); await request;
  expect(applicationStore.getState().projects).toEqual([other]);
  expect(h.model.setRemovalProject).not.toHaveBeenCalled(); expect(h.model.onProjectSelected).not.toHaveBeenCalled();
});

test("Delete with a failed response reconciles Cancelled without turning a retry into Remove", async () => {
  const h = harness(); let removes = 0;
  const change = h.model.selectedChange!;
  h.model.changeDeleteConfirmation = { change, status: "confirming" };
  mockIPC(command => {
    if (command === "read_change_delete_impact") return null;
    if (command === "delete_change") throw new Error("response interrupted after cancellation");
    if (command === "get_change_projection") return {
      ...changeRuntimeFixture({ state: { stage: "cancelled" } }),
      change: changeFixture({ id: change.id, projectId: h.id, stage: "Cancelled", revision: 2 }),
    };
    if (command === "remove_change") { removes++; return; }
    throw new Error(`Unexpected ${command}`);
  });
  await (await h.render()).deleteSelectedChange(change, true);
  expect(removes).toBe(0); expect(h.model.changeDeleteConfirmation?.status).toBe("deleted");
  expect(h.target.store.getState().operations.receipts["delete:draft"]?.kind).toBe("deleted");
});

test("a Principle mutation during an older semantic read reconciles a new read without publishing the superseded fragment", async () => {
  const h = harness(), old = deferred<PrincipleRecord[]>(); let reads = 0;
  const saved: PrincipleRecord = { key: "new-rule", title: "saved", content: "saved", scope: { kind: "project", projectId: h.id }, application: "optional", revision: 1 };
  mockIPC(command => {
    if (command === "list_project_principles") return ++reads === 1 ? old.promise : [saved];
    if (command === "create_principle") return saved;
    throw new Error(`Unexpected ${command}`);
  });
  const published: string[][] = [];
  const stop = h.target.store.subscribe(value => { if (value.principles) published.push(value.principles.map(item => item.key)); });
  const reading = refreshProjectCatalog(h.target, "principles"); await vi.waitUntil(() => reads === 1);
  const saving = (await h.render()).savePrinciple(); await h.act(() => {});
  old.resolve([]); await reading; await saving; stop();
  expect(reads).toBe(2); expect(published.every(keys => keys.includes(saved.key))).toBe(true);
  expect(h.target.store.getState().principles).toEqual([saved]);
});

test.each([
  ["global", "base"], ["global", "optional"], ["project", "base"], ["project", "optional"],
] as const)("create uses only the creation draft classification %s/%s", async (scope, application) => {
  const h = harness();
  h.model.principleScopeDraft = scope;
  h.model.principleApplicationDraft = application;
  const saved: PrincipleRecord = {
    key: "created", title: h.model.principleTitleDraft, content: h.model.principleContentDraft,
    scope: scope === "global" ? { kind: "global" } : { kind: "project", projectId: h.id },
    application, revision: 1,
  };
  let payload: Record<string, unknown> | undefined;
  mockIPC((command, arguments_) => {
    if (command === "create_principle") { payload = ipcArguments(arguments_); return saved; }
    if (command === "list_project_principles") return [saved];
    throw new Error(`Unexpected ${command}`);
  });
  const saving = (await h.render()).savePrinciple(); await h.act(() => {}); await saving;
  expect(payload?.scope).toBe(scope);
  expect(payload?.application).toBe(application);
  expect(payload?.title).toBe(h.model.principleTitleDraft);
  expect(payload?.content).toBe(h.model.principleContentDraft);
});

test("failed registry refresh preserves known Projects and ends A loading with its own retryable error", async () => {
  const h = harness(), original = project(h.id);
  applicationStore.setState({ projects: [original] });
  let calls = 0;
  mockIPC(command => {
    if (command === "list_projects") { if (++calls === 1) throw new Error("registry unavailable"); return [original]; }
    throw new Error(`Unexpected ${command}`);
  });
  await (await h.render()).refreshProjects();
  let feedback = await h.render();
  expect(feedback.loading).toBe(false); expect(feedback.projectRegistryError).toBeDefined();
  expect(applicationStore.getState().projects).toEqual([original]); expect(h.model.onProjectSelected).not.toHaveBeenCalled();
  await feedback.refreshProjects(); feedback = await h.render();
  expect(feedback.projectRegistryError).toBeNull(); expect(feedback.loading).toBe(false);
});

test("an unrelated Change failure remains in P while current-target error follows the selected editor", async () => {
  const h = harness(), original = h.model.selectedChange!;
  mockIPC(command => { if (command === "update_change_draft") throw new Error("A save failed"); throw new Error(`Unexpected ${command}`); });
  await (await h.render()).saveDraftSection();
  const failure = h.target.store.getState().operations.tasks["draft:draft"]?.error;
  expect((await h.render()).projectActionError).toBe(failure);
  h.model.selectedChange = changeFixture({ id: "B", projectId: h.id, stage: "Draft" });
  expect((await h.render()).projectActionError).toBeNull();
  h.model.selectedChange = original;
  expect((await h.render()).projectActionError).toBe(failure);
});

test.each([false, true])("Cancelled 方案重试保留命令身份，导航已离开时只提交回执 (%s)", async leave => {
  const h = harness();
  const source = changeFixture({ id: "cancelled", projectId: h.id, stage: "Cancelled", revision: 12 });
  const draft = changeFixture({ id: "copied", projectId: h.id, stage: "Draft" });
  h.model.selectedChange = source;
  const opened = vi.fn();
  const storedBefore = localStorage.length;
  const response = deferred<Change>();
  const requests: unknown[] = [];
  mockIPC((name, payload) => {
    const request = (payload ?? {}) as Record<string, unknown>;
    if (name === "get_draft_creation_command") {
      return { commandId: request.commandId, createdChange: draft,
        action: actionExecutionFixture({ id: `draft-creation:${request.commandId}`, projectId: h.id,
          changeId: draft.id, kind: "defineChange", status: "completed",
          sourceCommandId: String(request.commandId), presentation: "inline" }), definition: null, error: null };
    }
    expect(name).toBe("create_draft_from_cancelled_plan");
    requests.push(payload);
    if (requests.length === 1) throw new Error("response lost");
    return response.promise;
  });

  await (await h.render()).createDraftFromPlan(source, opened);
  expect(opened).not.toHaveBeenCalled();
  expect(localStorage.length).toBe(storedBefore + 1);
  await h.remount();
  const retry = (await h.render()).createDraftFromPlan(source, opened);
  await (await h.render()).createDraftFromPlan(source, opened);
  expect((await h.render()).creatingDraftFromPlan).toBe(true);
  if (leave) await h.switchProject();
  response.resolve(draft);
  await retry;
  expect(requests).toHaveLength(2);
  expect(requests[0]).toEqual(expect.objectContaining({ projectId: h.id, changeId: source.id, expectedRevision: 12, commandId: expect.any(String) }));
  expect(requests[1]).toEqual(requests[0]);
  expect(localStorage.length).toBe(storedBefore);
  expect(h.target.store.getState().operations.receipts["draftFromPlan:cancelled"]).toEqual({ kind: "change", value: draft });
  if (leave) expect(opened).not.toHaveBeenCalled();
  else expect(opened).toHaveBeenCalledExactlyOnceWith(draft);
});

test.each([false, true])("项目与空间复用创建命令并保留规范、原则和交付范围，带定稿 %s", async withOriginal => {
  const h = harness();
  const created = changeFixture({ id: "delivery", projectId: h.id, stage: "Draft" });
  const materials = withOriginal ? [{ space: "navigation", version: "original", manifest: "digest" }] : [];
  const requirements = [{ key: "open", content: "恢复焦点", scenarios: ["从详情返回看板"], versions: materials.map(m => m.version) }];
  const plan = "切换详情后回到原卡片";
  h.setDraft({ ...h.getDraft(), description: plan, specKeys: ["navigation"], principleKeys: ["focus"],
    destinationRef: "main", delivery: { plan: "earlier text", materials, requirements } });
  const inputs: unknown[] = [];
  mockIPC((name, args) => {
    if (name === "create_change") { inputs.push(args); return created; }
    if (name === "get_change_runtime_selection" || name === "set_change_runtime_selection")
      return { projectId: h.id, changeId: created.id, inheritProjectDefaults: false, selectedServiceIds: ["web"], revision: 1, updatedAtMs: 1 };
    throw new Error(name);
  });
  await (await h.render()).saveChange();
  expect(inputs).toEqual([expect.objectContaining({
    projectId: h.id, destinationRef: "main", specKeys: ["navigation"], principleKeys: ["focus"],
    description: plan, commandId: expect.any(String), delivery: { plan, materials, requirements },
  })]);
  expect(h.target.store.getState().operations.receipts.create).toEqual({ kind:"change", value:created });
});

test("表单创建经过同一创建命令并在建档后保存本次服务配置", async () => {
  const h = harness();
  const created = changeFixture({ id: "created-form", projectId: h.id, stage: "Draft" });
  const calls: { name: string; args: Record<string, unknown> }[] = [];
  mockIPC((name, args) => {
    calls.push({ name, args: args as Record<string, unknown> });
    if (name === "create_change") return created;
    if (name === "get_change_runtime_selection") return { projectId: h.id, changeId: created.id, inheritProjectDefaults: true, selectedServiceIds: [], revision: 0, updatedAtMs: 1 };
    if (name === "set_change_runtime_selection") return { projectId: h.id, changeId: created.id, inheritProjectDefaults: false, selectedServiceIds: ["web"], revision: 1, updatedAtMs: 2 };
    throw new Error(`Unexpected ${name}`);
  });
  await (await h.render()).saveChange();
  expect(calls.map(call => call.name)).toEqual(["create_change", "get_change_runtime_selection", "set_change_runtime_selection"]);
  expect(calls[0]!.args.commandId).toEqual(expect.any(String));
  expect(calls[1]!.args.changeId).toBe(created.id);
  expect(calls[2]!.args.selectedServiceIds).toEqual(["web"]);
  expect(h.target.store.getState().operations.receipts.create).toEqual({ kind: "change", value: created });
});


test("表单服务保存失败时保留部分成功与恢复入口", async () => {
  const h = harness();
  const created = changeFixture({ id: "created-form", projectId: h.id, stage: "Draft" });
  let commandId = "";
  let action = actionExecutionFixture({ id: "placeholder", projectId: h.id, kind: "defineChange", status: "completed" });
  mockIPC((name, args) => {
    const request = (args ?? {}) as Record<string, unknown>;
    if (name === "create_change") { commandId = String(request.commandId); return created; }
    if (name === "get_change_runtime_selection") return { projectId: h.id, changeId: created.id, inheritProjectDefaults: true, selectedServiceIds: [], revision: 0, updatedAtMs: 1 };
    if (name === "set_change_runtime_selection") throw new Error("服务配置拒绝");
    if (name === "get_draft_creation_command") {
      action = actionExecutionFixture({ id: `draft-creation:${commandId}`, projectId: h.id, changeId: created.id,
        kind: "defineChange", status: "completed", sourceCommandId: commandId, presentation: "inline",
        steps: [{ key: "createDraft", status: "completed", dependsOn: [] }] });
      return { commandId, createdChange: created, action, definition: null, error: null };
    }
    throw new Error(`Unexpected ${name}`);
  });
  await (await h.render()).saveChange();
  await render(<ActionExecutionDialog projectId={h.id} executions={[]} locale="zh-CN" onOpenDiagnostics={() => {}} />);
  await expect.poll(() => document.querySelector('[role="dialog"]')?.textContent).toContain("部分成功");
  const text = document.querySelector('[role="dialog"]')!.textContent;
  expect(text).toContain("服务配置尚未保存");
  expect(text).toContain("重试保存配置");
});


test("Cancelled 回读失败保留原命令和恢复入口", async () => {
  const h = harness();
  const source = changeFixture({ id: "cancelled", projectId: h.id, stage: "Cancelled", revision: 12 });
  const draft = changeFixture({ id: "copied", projectId: h.id, stage: "Draft" });
  const opened = vi.fn();
  mockIPC((name) => {
    if (name === "create_draft_from_cancelled_plan") return draft;
    if (name === "get_draft_creation_command") throw new Error("回读不可用");
    throw new Error(`Unexpected ${name}`);
  });
  const storedBefore = localStorage.length;
  await (await h.render()).createDraftFromPlan(source, opened);
  expect(opened).not.toHaveBeenCalled();
  expect(localStorage.length).toBe(storedBefore + 1);
  await render(<ActionExecutionDialog projectId={h.id} executions={[]} locale="zh-CN" onOpenDiagnostics={() => {}} />);
  await expect.poll(() => document.querySelector('[role="dialog"]')?.textContent).toContain("未完成");
  expect(document.querySelector('[role="dialog"]')!.textContent).toContain("重试");
});

test("Delete rechecks initiative completion impact before submitting", async () => {
  const h = harness();
  const change = h.model.selectedChange!;
  let impact = { initiativeId: "initiative:a", title: "专项 A", completes: true };
  let deletes = 0;
  mockIPC(command => {
    if (command === "read_change_delete_impact") return impact;
    if (command === "delete_change") {
      deletes++;
      return { projectId: h.id, changeId: change.id, revision: change.revision, kind: "delete" };
    }
    throw new Error(`Unexpected ${command}`);
  });
  await (await h.render()).deleteSelectedChange(change);
  expect(h.model.changeDeleteConfirmation?.impact).toEqual(impact);
  impact = { ...impact, title: "专项 B" };
  await (await h.render()).deleteSelectedChange(change, true);
  expect(deletes).toBe(0);
  expect(h.model.changeDeleteConfirmation?.status).toBe("confirming");
  expect(h.model.changeDeleteConfirmation?.impact?.title).toBe("专项 B");
  await (await h.render()).deleteSelectedChange(change, true);
  expect(deletes).toBe(1);
});

test("Delete keeps the shown completion warning when the recheck cannot be read", async () => {
  const h = harness();
  const change = h.model.selectedChange!;
  let reads = 0;
  let deletes = 0;
  mockIPC(command => {
    if (command === "read_change_delete_impact") {
      reads++;
      if (reads === 1) return { initiativeId: "initiative:a", title: "专项 A", completes: true };
      throw new Error("impact read failed");
    }
    if (command === "delete_change") { deletes++; return {}; }
    throw new Error(`Unexpected ${command}`);
  });
  await (await h.render()).deleteSelectedChange(change);
  await (await h.render()).deleteSelectedChange(change, true);
  expect(deletes).toBe(0);
  expect(h.model.changeDeleteConfirmation?.status).toBe("confirming");
  expect(h.model.changeDeleteConfirmation?.impact?.title).toBe("专项 A");
  expect(h.model.changeDeleteConfirmation?.error).toBeDefined();
});
