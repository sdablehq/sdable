import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { act, createContext, createElement, useContext, useLayoutEffect, type ReactNode, type ComponentProps } from "react";
import { userEvent } from "vitest/browser";
import { cleanup, render as renderComponent, renderHook, type RenderResult } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { createProjectStore, publishProjectProjection, type ProjectStore } from "./projectStore";
import { createWorkspaceStore } from "../workspace/workspaceStore";
import { WorkspaceStoreContext } from "../workspace/useWorkspaceStore";
import { publishServiceReceipt } from "./serviceProjection";
import { projectProjectionFixture } from "../../../../../quality/fixtures/data/project-projection";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { readPreviewRuntime, readAttemptServiceCatalog, runPreviewRuntimeAction, retainPreviewRuntime, retainAttemptServiceCatalog } from "./runtimeReads";
import { previewRuntimeIdentity, previewActionIdentity } from "./runtimeData";
import type { AttemptServiceBinding } from "../../types/runtime";
import type { ActionExecution } from "../../types/action";
import type { PreviewRuntimeStatus } from "../../lib/desktop";
import * as host from "../../lib/desktop";
import { ManagedExecutionPreview } from "../../features/projects/ManagedExecutionPreview";
import { ExecutionRuntimeLogs } from "../../features/actions/ExecutionRuntimeLogs";
import { AppResponseError } from "../../lib/errors";
import { errorReporter } from "../../lib/errorReporting";
import { useProjectEntryLifecycleActions } from "../../features/projects/useProjectEntryLifecycleActions";
import type { LifecycleActionScope } from "../../features/projects/lifecycleActionScope";
import { emptyChangeDetail } from "../../actions/changeDetailReads";
import { setProjectionExitPaused } from "../../actions/readAdmission";
import { locales } from "../../i18n/locales";
import { clearActionPresentation } from "../../features/actions/actionPresentation";

const hooks = vi.hoisted(() => ({
  scope: null as ProjectStore | null,
  requestApproval: vi.fn(),
}));
vi.mock("../../lib/desktop", async original => ({ ...await original<typeof import("../../lib/desktop")>(), getPreviewRuntimeStatus: vi.fn(), listAttemptServices: vi.fn(), previewRuntimeAction: vi.fn(),
  approveAndRunChange: vi.fn(), readChangeProjection: vi.fn(),
  getActionObservation: () => { throw new Error("Action observation is not supplied by this fixture"); },
  getAcceptProgress: () => { throw new Error("Accept progress is not supplied by this fixture"); },
  listActionExecutions: vi.fn(async () => []), getProjectionInvalidationRevision: vi.fn(async () => 0),
  projectScopes: { setPaused: vi.fn(), invalidate: vi.fn() }, isDesktopShellAvailable: () => true }));
vi.mock("./useProjectStore", () => ({ useProjectScope: () => hooks.scope }));
vi.mock("../../features/projects/useApproveAndRunConfirmation", () => ({ useApproveAndRunConfirmation: () => ({ confirmationDialog: null, requestApproval: hooks.requestApproval }) }));
vi.mock("../../features/projects/ExecutionPreview", () => ({ ExecutionPreview: (props: Record<string, any>) =>
  createElement(Leaf, { name: "preview", value: props }, props.lifecycle, props.progress) }));
vi.mock("../../features/projects/ExecutionLogs", () => ({ ExecutionLogs: (props: Record<string, any>) => createElement(Leaf, { name: "logs", value: props }) }));
vi.mock("../../features/projects/previewBrowser/PreviewBrowserPanel", () => ({ PreviewBrowserPanel: () => null }));
vi.mock("../../features/actions/ExecutionProgress", () => ({ ExecutionProgress: () => null }));
vi.mock("../../features/actions/ActionExecutionDialog", () => ({ ExecutionProgressDialog: (props: Record<string, any>) => createElement(Leaf, { name: "dialog", value: props }) }));
vi.mock("../../features/projects/ExecutionUnreadyDialog", () => ({ ExecutionUnreadyDialog: () => null }));
vi.mock("../../components/ui/ErrorProjection", () => ({ ErrorProjection: (props: Record<string, any>) => createElement(Leaf, { name: "error", value: props }) }));
type Observation = { preview?: Record<string, any>; logs?: Record<string, any>; dialog?: Record<string, any>; error?: Record<string, any> };
const ObservationContext = createContext<Observation>({});
function Leaf({ name, value, children }: { name: keyof Observation; value: Record<string, any>; children?: ReactNode }) {
  const observation = useContext(ObservationContext);
  useLayoutEffect(() => { observation[name] = value; return () => { delete observation[name]; }; }, [observation, name, value]);
  return children;
}

const target = { changeId: "C", attemptId: "one", basisDigest: "basis:one" };
const service = (attemptId = "one", changeId = "C", revision = 1): AttemptServiceBinding => ({
  projectId: "P", changeId, attemptId, serviceId: "web", runtimeRevision: revision,
  runtimeBasisDigest: `basis:${attemptId}`, runtimeInstanceName: `instance:${attemptId}`, worktreePath: "workspace",
  state: "stopped", observations: [], preview: null,
});
const execution = (id = "exec", revision = 1, attemptId = "one", changeId = "C"): ActionExecution => ({
  id, revision, projectId: "P", changeId, attemptId, domain: "preview", actor: { kind: "human" }, kind: "startPreview",
  title: id, presentation: "dialog", status: "completed", startedAtMs: 1, updatedAtMs: revision, deadlineAtMs: 0,
  resultSourceTurnId: null, steps: [], outputs: [], recoverable: false,
});
const status = (attemptId = "one", changeId = "C", action: ActionExecution | null = execution("exec", 1, attemptId, changeId)): PreviewRuntimeStatus => ({
  services: [service(attemptId, changeId)], execution: action, operating: false, hasStartTargets: true, configurationChanged: false,
  previewContext: { availability: "unknown", reason: null, diagnostic: null, services: [], projectServices: null,
    selection: { source: "frozen", basisDigest: `basis:${attemptId}`, selectedServiceIds: ["web"], effectiveServices: [] } },
});
function deferred<T>() { let resolve!: (value: T) => void; let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; }); return { promise, resolve, reject }; }
beforeEach(() => { vi.resetAllMocks(); mockIPC(() => undefined, { shouldMockEvents: true }); });
afterEach(async () => { await cleanup(); clearMocks(); clearActionPresentation(); vi.useRealTimers(); setProjectionExitPaused(false); });

type View = Observation & { container: HTMLElement };
function consumer(scope: ProjectStore) {
  const container = document.body.appendChild(document.createElement("div"));
  const view: View = { container };
  const workspace = createWorkspaceStore();
  let mounted: RenderResult | undefined;
  async function dispose() {
    await mounted?.unmount();
    mounted = undefined;
  }
  async function render(node: ReactNode) {
    hooks.scope = scope;
    const tree = createElement(WorkspaceStoreContext.Provider, { value: workspace }, createElement(ObservationContext.Provider, { value: view }, node));
    if (mounted) await mounted.rerender(tree);
    else mounted = await renderComponent(tree, { container });
    return view;
  }
  const props = { projectId: "P", changeId: "C", services: [service()], selected: service(), captures: [], locale: "zh-CN",
    t: locales["zh-CN"], busy: false, presenting: false, previewActivityKnown: true, previewTakeoverPending: false,
    onService() {}, onRefresh() {}, onCapture() {}, onPresent() {}, onDeleteCapture() {}, onOpenPreviewSettings() {},
  } as ComponentProps<typeof ManagedExecutionPreview>;

  return { props, dispose,
    preview() { return render(createElement(ManagedExecutionPreview, props)); },
    logs(attemptId: string) { return render(createElement(ExecutionRuntimeLogs, { projectId: "P", attemptId, status: "completed", locale: "zh-CN" })); },
  };
}
function startButton(view: View) { return view.container.querySelector<HTMLButtonElement>('button[aria-label="启动预览"]')!; }
async function start(view: View) { const button = startButton(view); expect(button.disabled).toBe(false); await userEvent.click(button); }
async function progress(view: View) { const button = Array.from(view.container.querySelectorAll("button")).find(button => button.textContent === "查看进度")!; await userEvent.click(button); }
async function openLogs(view: View) { await userEvent.click(view.container.querySelector<HTMLButtonElement>('button[aria-expanded]')!); }
const readError = (view: View) => view.error?.error ?? null;
function lifecycleInput(scope: ProjectStore): LifecycleActionScope {
  return {
    projectScope: scope, selectedProject: { id: scope.projectId, name: scope.projectId, sourcePath: "source", sdablePath: "managed", managementPath: "managed", gitStatus: "existing", available: true },
    selectedChange: null, selectedAttempt: null, selectedAttemptService: null, changeRuntimeById: {}, acceptProgress: null,
    locale: "zh-CN", t: locales["zh-CN"], activeSessionSpace: "changes",
    selectedProjectIdRef: { current: scope.projectId }, selectedChatSessionIdRef: { current: null },
    setSelectedChangeId: vi.fn(), setSessionActivationError: vi.fn(), setChatSurface: vi.fn(), setWorkspaceView: vi.fn(), setError: vi.fn(), navigatePage: vi.fn(),
  };
}

it("two Preview consumers share one query and observe one canonical execution across event and older status", async () => {
  const scope = createProjectStore("P"); const first = deferred<PreviewRuntimeStatus>();
  vi.mocked(host.getPreviewRuntimeStatus).mockReturnValueOnce(first.promise);
  const one = consumer(scope); const two = consumer(scope); (await one.preview()); (await two.preview());
  expect(host.getPreviewRuntimeStatus).toHaveBeenCalledTimes(1);
  await act(async () => { first.resolve(status()); }); await progress((await one.preview()));
  const updated = execution("exec", 4);
  await emit("sdable-action-execution-progress", updated);
  expect((await one.preview()).dialog?.execution).toBe(scope.store.getState().facts.executions[0]);
  expect((await one.preview()).dialog?.execution).toBe(updated);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status());
  await readPreviewRuntime(scope, target); await progress((await two.preview()));
  expect((await two.preview()).dialog?.execution).toBe(updated);
  expect(scope.store.getState().facts.executions).toEqual([updated]);
  const failure = new AppResponseError({ code: 30501, message: "status failed", data: null });
  vi.mocked(host.getPreviewRuntimeStatus).mockRejectedValue(failure); await readPreviewRuntime(scope, target);
  expect(scope.store.getState().facts.executions).toEqual([updated]);
  expect(scope.store.getState().runtime.previews[previewRuntimeIdentity(target)]?.error).toBe(failure);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status()); await readPreviewRuntime(scope, target);
  expect(scope.store.getState().runtime.previews[previewRuntimeIdentity(target)]?.error).toBeNull();
  expect((await one.preview()).dialog?.execution).toBe(updated);
});

it("a Preview status switches its exact execution without exposing an absent selected result", async () => {
  const scope = createProjectStore("P");
  const release = retainPreviewRuntime(scope, target);
  const combinations: Array<[string, boolean]> = [];
  const stop = scope.store.subscribe(state => {
    const id = state.runtime.previews[previewRuntimeIdentity(target)]?.value?.executionId;
    if (id) combinations.push([id, state.facts.executions.some(item => item.id === id)]);
  });
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValueOnce(status("one", "C", execution("old")));
  await readPreviewRuntime(scope, target);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValueOnce(status("one", "C", execution("new")));
  await readPreviewRuntime(scope, target);
  expect(combinations.length).toBeGreaterThan(0);
  expect(combinations.every(([, present]) => present)).toBe(true);
  expect(scope.store.getState().facts.executions.map(item => item.id)).toEqual(["new"]);
  stop(); release();
});

it.each(["Change", "Attempt"])("late action receipt cannot update a new %s view; unmount issues no stop", async switchKind => {
  const scope = createProjectStore("P"); vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status("one", "C", null));
  const originalResults: string[] = [];
  const stopObserving = scope.store.subscribe(state => { for (const item of state.facts.executions) originalResults.push(item.changeId ?? ""); });
  const rt = consumer(scope); (await rt.preview());
  const action = deferred<{ executionId: string }>(); vi.mocked(host.previewRuntimeAction).mockReturnValue(action.promise);
  await start((await rt.preview()));
  const changeId = switchKind === "Change" ? "D" : "C";
  rt.props.changeId = changeId; rt.props.selected = service("two", changeId); rt.props.services = [rt.props.selected];
  if (switchKind === "Attempt") scope.store.setState(state => ({ details: { ...state.details,
    C: { ...emptyChangeDetail, value: { ...changeRuntimeFixture({ state: { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] } }), change: changeFixture({ id: "C", projectId: "P", stage: "Running", attemptId: "two" }) } },
  } }));
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status("two", changeId, null)); (await rt.preview());
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status("one", "C"));
  await act(async () => { action.resolve({ executionId: "exec" }); });
  expect((await rt.preview()).dialog).toBeFalsy(); expect((await rt.preview()).preview!.services[0].attemptId).toBe("two");
  if (switchKind === "Change") expect(originalResults).toContain("C");
  else expect(scope.store.getState().facts.executions).toEqual([]);
  (await rt.dispose()); expect(host.previewRuntimeAction).toHaveBeenCalledTimes(1);
  expect(host.previewRuntimeAction).toHaveBeenCalledWith("P", "C", "start"); stopObserving();
});

it("old Attempt status cannot overwrite the same Change after its authoritative Attempt changes", async () => {
  const scope = createProjectStore("P"); const pending = deferred<PreviewRuntimeStatus>();
  vi.mocked(host.getPreviewRuntimeStatus).mockReturnValueOnce(pending.promise);
  const old = readPreviewRuntime(scope, target); await vi.waitUntil(() => vi.mocked(host.getPreviewRuntimeStatus).mock.calls.length === 1);
  const binding = service("two");
  scope.store.setState(state => ({
    facts: { ...state.facts, attemptServices: [binding] },
    details: { ...state.details,
      C: { ...emptyChangeDetail, value: { ...changeRuntimeFixture({ state: { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] } }), change: changeFixture({ id: "C", projectId: "P", stage: "Running", attemptId: "two" }) } },
    },
  }));
  pending.resolve(status()); await old;
  expect(scope.store.getState().facts.attemptServices).toEqual([binding]); expect(scope.store.getState().facts.executions).toEqual([]);
  expect(scope.store.getState().runtime.previews[previewRuntimeIdentity(target)]).toBeUndefined();
});

it("runtime log consumers share the Project catalog and preserve retained stopped bindings on failed reads", async () => {
  const scope = createProjectStore("P"); const pending = deferred<AttemptServiceBinding[]>();
  vi.mocked(host.listAttemptServices).mockReturnValueOnce(pending.promise);
  const one = consumer(scope); const two = consumer(scope);
  await openLogs((await one.logs("one"))); await openLogs((await two.logs("two")));
  (await one.logs("one")); (await two.logs("two")); expect(host.listAttemptServices).toHaveBeenCalledTimes(1);
  await act(async () => { pending.resolve([service(), service("two")]); });
  const services = (view: View) => view.logs?.services;
  expect(services((await one.logs("one")))).toEqual([service()]); expect(services((await two.logs("two")))).toEqual([service("two")]);
  const failure = new AppResponseError({ code: 30501, message: "read failed", data: null });
  vi.mocked(host.listAttemptServices).mockRejectedValue(failure); await expect(readAttemptServiceCatalog(scope)).rejects.toBe(failure);
  expect(services((await one.logs("one")))).toEqual([service()]); expect(scope.store.getState().runtime.serviceCatalog.error).toBe(failure);
  (await one.dispose()); (await two.dispose()); expect(host.previewRuntimeAction).not.toHaveBeenCalled();
});

it("command errors keep their original diagnostic under the exact operation identity", async () => {
  const scope = createProjectStore("P"); const failure = new AppResponseError({ code: 90801, message: "outcome unknown", data: { context: { executionOutcome: "unconfirmed" } } });
  vi.mocked(host.previewRuntimeAction).mockRejectedValue(failure);
  await expect(runPreviewRuntimeAction(scope, target, "start")).rejects.toBe(failure);
  expect(scope.store.getState().operations.tasks[previewActionIdentity(target, "start")]).toEqual({ pending: false, error: failure });
  expect(host.getPreviewRuntimeStatus).not.toHaveBeenCalled(); expect(host.previewRuntimeAction).toHaveBeenCalledTimes(1);
});


it("a delayed complete service list rereads after a newer scoped status instead of deleting its binding", async () => {
  const scope = createProjectStore("P"); const old = deferred<AttemptServiceBinding[]>();
  const release = retainAttemptServiceCatalog(scope);
  vi.mocked(host.listAttemptServices).mockReturnValueOnce(old.promise).mockResolvedValueOnce([service()]);
  const pending = readAttemptServiceCatalog(scope); await vi.waitUntil(() => vi.mocked(host.listAttemptServices).mock.calls.length === 1);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status()); await readPreviewRuntime(scope, target);
  old.resolve([]); await pending; release();
  expect(scope.store.getState().facts.attemptServices).toEqual([service()]);
  expect(host.listAttemptServices).toHaveBeenCalledTimes(2); expect(scope.canRelease()).toBe(true);
});

it("after an exact command receipt, a failed default poll is visible and disables actions without dropping execution; a real poll clears it", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const scope = createProjectStore("P"); const rt = consumer(scope);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status("one", "C", null));
  (await rt.preview());
  const confirmed = execution("command");
  vi.mocked(host.previewRuntimeAction).mockResolvedValue({ executionId: confirmed.id });
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status("one", "C", confirmed));
  await start((await rt.preview()));
  expect((await rt.preview()).dialog?.execution).toBe(confirmed);
  expect(Object.keys(scope.store.getState().runtime.previews)).toHaveLength(2);
  const failure = new AppResponseError({ code: 30501, message: "poll failed after command", data: { errorId: "poll" } });
  vi.mocked(host.getPreviewRuntimeStatus).mockRejectedValue(failure);
  await vi.advanceTimersByTimeAsync(1000);
  expect(readError((await rt.preview()))).toBe(failure);
  expect(startButton((await rt.preview())).disabled).toBe(true);
  expect((await rt.preview()).dialog?.execution).toBe(confirmed);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status("one", "C", confirmed));
  await vi.advanceTimersByTimeAsync(1000);
  expect(readError((await rt.preview()))).toBeNull();
  expect(startButton((await rt.preview())).disabled).toBe(false);
  expect(Object.keys(scope.store.getState().runtime.previews)).toEqual([previewRuntimeIdentity(target)]);
  (await rt.dispose());
  expect(scope.store.getState().runtime.previews).toEqual({});
  expect(scope.store.getState().facts.executions).toEqual([]);
  expect(host.previewRuntimeAction).toHaveBeenCalledTimes(1);
});

it("hidden Preview keeps its status and resumes observing only when shown again", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  const scope = createProjectStore("P"); const rt = consumer(scope);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status());
  (await rt.preview());
  const key = previewRuntimeIdentity(target);
  const previous = scope.store.getState().runtime.previews[key]?.value;
  expect(previous).toBeTruthy();
  expect(host.getPreviewRuntimeStatus).toHaveBeenCalledTimes(1);
  rt.props.visible = false;
  (await rt.preview());
  await vi.advanceTimersByTimeAsync(60_000);
  expect(host.getPreviewRuntimeStatus).toHaveBeenCalledTimes(1);
  expect(scope.store.getState().runtime.previews[key]?.value).toBe(previous);
  rt.props.visible = true;
  (await rt.preview());
  expect(host.getPreviewRuntimeStatus).toHaveBeenCalledTimes(2);
});

it("hiding Preview stops a stale in-flight sample from triggering another Host read", async () => {
  const scope = createProjectStore("P");
  const first = deferred<PreviewRuntimeStatus>();
  vi.mocked(host.getPreviewRuntimeStatus).mockReturnValueOnce(first.promise).mockResolvedValue(status());
  const rt = consumer(scope);
  (await rt.preview());
  await emit("sdable-action-execution-progress", execution("exec", 2));
  rt.props.visible = false;
  (await rt.preview());
  await act(async () => { first.resolve(status()); });
  expect(host.getPreviewRuntimeStatus).toHaveBeenCalledTimes(1);
  rt.props.visible = true;
  (await rt.preview());
  expect(host.getPreviewRuntimeStatus).toHaveBeenCalledTimes(2);
});

it("the final Preview consumer releases its payload after the pending read settles and remount reads afresh", async () => {
  const scope = createProjectStore("P"); const first = deferred<PreviewRuntimeStatus>(); const second = deferred<PreviewRuntimeStatus>();
  vi.mocked(host.getPreviewRuntimeStatus).mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
  const one = consumer(scope); const two = consumer(scope); (await one.preview()); (await two.preview());
  (await one.dispose()); expect(scope.canRelease()).toBe(false);
  (await two.dispose()); expect(scope.canRelease()).toBe(false);
  expect(Object.keys(scope.store.getState().runtime.previews)).toHaveLength(1);
  await act(async () => { first.resolve(status()); });
  expect(scope.store.getState().runtime.previews).toEqual({}); expect(scope.canRelease()).toBe(true);
  expect(scope.store.getState().facts.executions).toEqual([]);
  expect(scope.store.getState().facts.attemptServices).toEqual([service()]);
  const reopened = consumer(scope); (await reopened.preview());
  expect(host.getPreviewRuntimeStatus).toHaveBeenCalledTimes(2);
  await act(async () => { second.resolve(status()); });
  expect(readError((await reopened.preview()))).toBeNull();
  (await reopened.dispose()); expect(scope.store.getState().runtime.previews).toEqual({});
  expect(host.previewRuntimeAction).not.toHaveBeenCalled();
});

it("a released target's late failure cannot appear on the next target, and repeated targets do not retain Preview payloads", async () => {
  const scope = createProjectStore("P"); const old = deferred<PreviewRuntimeStatus>();
  vi.mocked(host.getPreviewRuntimeStatus).mockReturnValueOnce(old.promise);
  const rt = consumer(scope); (await rt.preview());
  rt.props.changeId = "next"; rt.props.selected = service("two", "next"); rt.props.services = [rt.props.selected];
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status("two", "next")); (await rt.preview());
  await act(async () => { old.reject(new AppResponseError({ code: 30501, message: "old target failed", data: null })); });
  expect(readError((await rt.preview()))).toBeNull();
  expect(Object.keys(scope.store.getState().runtime.previews)).toHaveLength(1);
  for (let index = 0; index < 20; index++) {
    const attemptId = `attempt:${index}`; const changeId = `change:${index}`;
    rt.props.changeId = changeId; rt.props.selected = service(attemptId, changeId); rt.props.services = [rt.props.selected];
    vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status(attemptId, changeId, execution(`execution:${index}`, 1, attemptId, changeId)));
    (await rt.preview());
    expect(Object.keys(scope.store.getState().runtime.previews)).toHaveLength(1);
  }
  (await rt.dispose()); expect(scope.store.getState().runtime.previews).toEqual({}); expect(scope.canRelease()).toBe(true);
  expect(scope.store.getState().facts.executions).toHaveLength(0);
  expect(scope.store.getState().facts.attemptServices).toHaveLength(21);
  expect(host.previewRuntimeAction).not.toHaveBeenCalled();
});

it("a failed Preview read still reports its original error after its last consumer leaves", async () => {
  const scope = createProjectStore("P");
  const pending = deferred<PreviewRuntimeStatus>();
  const failure = new AppResponseError({ code: 30501, message: "old preview read failed", data: { errorId: "old-preview-read" } });
  const reports: unknown[] = [];
  const stop = errorReporter.subscribe(report => reports.push(report.error));
  const before = reports.length;
  vi.mocked(host.getPreviewRuntimeStatus).mockReturnValueOnce(pending.promise);
  const leave = retainPreviewRuntime(scope, target);
  const read = readPreviewRuntime(scope, target);
  await vi.waitUntil(() => vi.mocked(host.getPreviewRuntimeStatus).mock.calls.length === 1); leave();
  pending.reject(failure); await read;
  expect(reports.slice(before)).toContain(failure);
  expect(scope.store.getState().runtime.previews).toEqual({});
  stop();
});

it("manual refresh and runtime logs share the original Project service read and reconcile a newer Preview observation", async () => {
  const scope = createProjectStore("P"); const first = deferred<AttemptServiceBinding[]>();
  const refreshed = { ...service(), runtimeRevision: 2, state: "ready" as const };
  vi.mocked(host.listAttemptServices).mockReturnValueOnce(first.promise).mockResolvedValueOnce([refreshed]);
  const logs = consumer(scope); await openLogs((await logs.logs("one"))); (await logs.logs("one"));
  const input = lifecycleInput(scope);
  hooks.scope = scope;
  const workspace = createWorkspaceStore();
  const lifecycle = await renderHook(() => useProjectEntryLifecycleActions(input), {
    wrapper: ({ children }) => <WorkspaceStoreContext.Provider value={workspace}>{children}</WorkspaceStoreContext.Provider>,
  });
  const refreshing = lifecycle.result.current.refreshPreviewRuntime(); await lifecycle.act(() => {});
  expect(host.listAttemptServices).toHaveBeenCalledTimes(1);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status()); await readPreviewRuntime(scope, target);
  first.resolve([]); await refreshing;
  expect(host.listAttemptServices).toHaveBeenCalledTimes(2);
  expect(scope.store.getState().facts.attemptServices).toEqual([refreshed]);
  expect((await logs.logs("one")).logs?.services).toEqual([refreshed]);
  expect(input.setError).toHaveBeenLastCalledWith(null);
});

it("manual service-read failure retains facts and original diagnostic, retries recover, and late errors stay with the original Project", async () => {
  const scope = createProjectStore("P"); scope.store.setState(state => ({ facts: { ...state.facts, attemptServices: [service()] } }));
  const failure = new AppResponseError({ code: 30501, message: "service catalog failed", data: { errorId: "services" } });
  vi.mocked(host.listAttemptServices).mockRejectedValueOnce(failure).mockResolvedValueOnce([service("two")]);
  const input = lifecycleInput(scope);
  hooks.scope = scope;
  const workspace = createWorkspaceStore();
  const lifecycle = await renderHook(() => useProjectEntryLifecycleActions(input), {
    wrapper: ({ children }) => <WorkspaceStoreContext.Provider value={workspace}>{children}</WorkspaceStoreContext.Provider>,
  });
  await lifecycle.result.current.refreshPreviewRuntime();
  expect(scope.store.getState().facts.attemptServices).toEqual([service()]);
  expect(scope.store.getState().runtime.serviceCatalog.error).toBe(failure);
  expect(input.setError).toHaveBeenLastCalledWith(failure);
  await lifecycle.result.current.refreshPreviewRuntime();
  expect(scope.store.getState().facts.attemptServices).toEqual([service("two")]);
  expect(scope.store.getState().runtime.serviceCatalog.error).toBeNull(); expect(input.setError).toHaveBeenLastCalledWith(null);
  const late = deferred<AttemptServiceBinding[]>(); vi.mocked(host.listAttemptServices).mockReturnValueOnce(late.promise);
  const pending = lifecycle.result.current.refreshPreviewRuntime(); await vi.waitUntil(() => vi.mocked(host.listAttemptServices).mock.calls.length === 3);
  input.selectedProjectIdRef.current = "other"; vi.mocked(input.setError).mockClear();
  late.reject(failure); await pending;
  expect(input.setError).not.toHaveBeenCalled(); expect(scope.store.getState().runtime.serviceCatalog.error).toBe(failure);
  expect(scope.store.getState().facts.attemptServices).toEqual([service("two")]);
});

it("explicit refresh preserves its read admission while joining a paused ordinary service query", async () => {
  const scope = createProjectStore("P"); const first = deferred<AttemptServiceBinding[]>();
  vi.mocked(host.listAttemptServices).mockReturnValueOnce(first.promise).mockResolvedValueOnce([service()]);
  const ordinary = readAttemptServiceCatalog(scope); await vi.waitUntil(() => vi.mocked(host.listAttemptServices).mock.calls.length === 1);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue(status()); await readPreviewRuntime(scope, target);
  setProjectionExitPaused(true);
  const explicit = readAttemptServiceCatalog(scope, true); expect(explicit).toBe(ordinary);
  first.resolve([]); await explicit;
  expect(host.listAttemptServices).toHaveBeenCalledTimes(2);
  expect(scope.store.getState().facts.attemptServices).toEqual([service()]);
});

type ServiceReader = "catalog" | "preview";
function servicePublication(reader: ServiceReader, before: AttemptServiceBinding[], after: AttemptServiceBinding[]) {
  const first = deferred<AttemptServiceBinding[]>();
  vi.mocked(host.listAttemptServices).mockResolvedValue(after);
  vi.mocked(host.getPreviewRuntimeStatus).mockResolvedValue({ ...status(), services: after });
  if (reader === "catalog") vi.mocked(host.listAttemptServices).mockReturnValueOnce(first.promise);
  if (reader === "preview") vi.mocked(host.getPreviewRuntimeStatus).mockImplementationOnce(() => first.promise.then(services => ({ ...status(), services })));
  const scope = createProjectStore("P");
  publishServiceReceipt(scope, "C", before);
  const read = () => reader === "catalog" ? readAttemptServiceCatalog(scope, true) : readPreviewRuntime(scope, target, undefined, true);
  const publish = (writer: ServiceReader | "receipt") => writer === "catalog" ? readAttemptServiceCatalog(scope)
    : writer === "preview" ? readPreviewRuntime(scope, target) : publishServiceReceipt(scope, "C", after);
  const calls = () => (reader === "catalog" ? vi.mocked(host.listAttemptServices) : vi.mocked(host.getPreviewRuntimeStatus)).mock.calls.length;
  return { first, scope, read, publish, calls };
}

for (const [reader, writer] of [["catalog", "preview"], ["preview", "catalog"]] as const) {
  it.each(["add", "remove"] as const)(`${reader}: an older membership cannot undo a later ${writer} %s`, async change => {
    const before = change === "add" ? [] : [service()], after = change === "add" ? [service()] : [];
    const h = servicePublication(reader, before, after), reading = h.read();
    await vi.waitUntil(() => h.calls() === 1); await h.publish(writer);
    const observations: AttemptServiceBinding[][] = [];
    const stop = h.scope.store.subscribe(state => observations.push(state.facts.attemptServices));
    h.first.resolve(before); await reading; stop();
    expect(h.scope.store.getState().facts.attemptServices).toEqual(after);
    expect(observations.every(services => JSON.stringify(services) === JSON.stringify(after))).toBe(true);
    expect(h.calls()).toBe(2);
    expect(h.scope.canRelease()).toBe(true);
  });
}

it.each(["catalog", "preview"] as const)("%s: a completed command receipt fences an older service membership", async reader => {
  const after = [service()], h = servicePublication(reader, [], after), reading = h.read();
  await vi.waitUntil(() => h.calls() === 1); await h.publish("receipt");
  h.first.resolve([]); await reading;
  expect(h.scope.store.getState().facts.attemptServices).toEqual(after);
  expect(h.calls()).toBe(2);
});

it.each(["catalog", "preview"] as const)("%s: a late failure preserves newer services and an explicit retry recovers", async reader => {
  const after = [service()], h = servicePublication(reader, [], after), reading = h.read().catch(() => {});
  await vi.waitUntil(() => h.calls() === 1); await h.publish(reader === "preview" ? "catalog" : "preview");
  h.first.reject(new Error("old service read failed")); await reading;
  expect(h.scope.store.getState().facts.attemptServices).toEqual(after);
  expect(h.calls()).toBe(1);
  await h.read();
  expect(h.calls()).toBe(2);
  expect(h.scope.store.getState().facts.attemptServices).toEqual(after);
  expect(h.scope.canRelease()).toBe(true);
});

it("unrelated Change Preview reads keep independent membership and do not force each other to repeat", async () => {
  const scope = createProjectStore("P"), first = deferred<PreviewRuntimeStatus>();
  const other = { changeId: "D", attemptId: "two", basisDigest: "basis:two" };
  vi.mocked(host.getPreviewRuntimeStatus).mockReturnValueOnce(first.promise).mockResolvedValue(status("two", "D"));
  const reading = readPreviewRuntime(scope, target); await vi.waitUntil(() => vi.mocked(host.getPreviewRuntimeStatus).mock.calls.length === 1);
  await readPreviewRuntime(scope, other);
  first.resolve(status()); await reading;
  expect(host.getPreviewRuntimeStatus).toHaveBeenCalledTimes(2);
  expect(scope.store.getState().facts.attemptServices).toEqual([service("two", "D"), service()]);
});

it("service receipts retain a newer runtime basis and reconcile membership with the subsequent query", async () => {
  const scope = createProjectStore("P"), latest = service("one", "C", 5);
  publishProjectProjection(scope, projectProjectionFixture({ projectId: "P", attemptServices: [latest] }));
  publishServiceReceipt(scope, "C", [service("one", "C", 4)]);
  expect(scope.store.getState().facts.attemptServices).toEqual([latest]);
  vi.mocked(host.listAttemptServices).mockResolvedValue([]);
  await readAttemptServiceCatalog(scope, true);
  expect(scope.store.getState().facts.attemptServices).toEqual([]);
});

it("approve/run publishes its known receipt without a project snapshot", async () => {
  const ready = { ...service(), state: "ready" as const };
  const scope = createProjectStore("P");
  const change = changeFixture({ id: "C", projectId: "P", stage: "Running", attemptId: "one" });
  const result = deferred<Awaited<ReturnType<typeof host.approveAndRunChange>>>();
  vi.mocked(host.approveAndRunChange).mockReturnValue(result.promise);
  hooks.requestApproval.mockResolvedValue({ kind: "draft", change, graph: { currentCommit: "commit" }, locale: "zh-CN" });
  const input = lifecycleInput(scope);
  hooks.scope = scope;
  const workspace = createWorkspaceStore();
  const lifecycle = await renderHook(() => useProjectEntryLifecycleActions(input), {
    wrapper: ({ children }) => <WorkspaceStoreContext.Provider value={workspace}>{children}</WorkspaceStoreContext.Provider>,
  });
  const running = lifecycle.result.current.approveAndRunChange(change);
  await vi.waitUntil(() => vi.mocked(host.approveAndRunChange).mock.calls.length === 1);
  publishServiceReceipt(scope, "C", [{ ...service(), state: "starting" }]);
  result.resolve({ change, services: [ready], sessionId: "session" });
  await running;
  expect(scope.store.getState().facts.attemptServices).toEqual([ready]);
  expect(scope.store.getState().facts.projection).toBeNull();
  expect(host.approveAndRunChange).toHaveBeenCalledTimes(1);
});

it.each([false, true])("completed execution logs retain paused catalog demand only while open (leave=%s)", async leave => {
  setProjectionExitPaused(true);
  const scope = createProjectStore("P"), logs = consumer(scope);
  vi.mocked(host.listAttemptServices).mockResolvedValue([service()]);
  await openLogs((await logs.logs("one"))); (await logs.logs("one"));
  expect(host.listAttemptServices).not.toHaveBeenCalled();
  expect(scope.canRelease()).toBe(false);
  if (leave) (await logs.dispose());
  await act(async () => { setProjectionExitPaused(false); });
  expect(host.listAttemptServices).toHaveBeenCalledTimes(leave ? 0 : 1);
  if (!leave) expect((await logs.logs("one")).logs?.services).toEqual([service()]);
  (await logs.dispose()); expect(scope.canRelease()).toBe(true);
});

it("departed Preview consumers settle their query without reconciling an obsolete membership", async () => {
  const scope = createProjectStore("P"), first = deferred<PreviewRuntimeStatus>();
  const release = retainPreviewRuntime(scope, target);
  vi.mocked(host.getPreviewRuntimeStatus).mockReturnValue(first.promise);
  const reading = readPreviewRuntime(scope, target); await vi.waitUntil(() => vi.mocked(host.getPreviewRuntimeStatus).mock.calls.length === 1); release();
  const latest = service("two", "D");
  publishProjectProjection(scope, projectProjectionFixture({ projectId: "P", attemptServices: [latest] }));
  first.resolve(status()); await reading;
  expect(host.getPreviewRuntimeStatus).toHaveBeenCalledTimes(1);
  expect(scope.store.getState().facts.attemptServices).toEqual([latest]);
  expect(scope.canRelease()).toBe(true);
});
