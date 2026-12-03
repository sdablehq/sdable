import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, renderHook, type RenderHookResult } from "vitest-browser-react/pure";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { applicationStore } from "../../state/application/applicationStore";
import type { PreparationSnapshot } from "../../types/storage";
import type { Project } from "../../types/project";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { createProjectStore } from "../../state/project/projectStore";
import { createHistorySnapshot, publishHistory } from "../../state/project/sessionState";
import { retainHistoryWindow } from "../../state/project/historyRetention";
const host = vi.hoisted(() => ({ invoke: vi.fn() }));
const projectScopes = vi.hoisted(() => ({ scope: vi.fn() }));
vi.mock("../../lib/desktop", () => ({
  invoke: host.invoke, isDesktopShellAvailable: () => true,
  projectScopes: { scope: projectScopes.scope },
  listProjects: () => host.invoke("list_projects"),
  registerProject: vi.fn(), rebindProject: vi.fn(), unregisterProject: () => host.invoke("unregister_project"),
}));
import { readProjectPreparation, useStoragePreparation } from "./useStoragePreparation";
import { refreshRegisteredProjects } from "../../state/application/projectRegistry";

function snapshot(projectId: string, revision: number): PreparationSnapshot {
  return { projectId, revision, requestId: `${projectId}:prepare`, scope: "project", projectSourcePath: `/source/${projectId}`, projectManagementPath: `/managed/${projectId}`, status: "ready", lifecyclePhase: "Active", phase: "Ready", startedAtMs: 1, finishedAtMs: 2, error: null };
}
beforeEach(() => {
  vi.resetAllMocks();
  mockIPC(host.invoke, { shouldMockEvents: true });
  const scopes = new Map<string, ReturnType<typeof createProjectStore>>();
  projectScopes.scope.mockImplementation((id: string) => {
    if (!scopes.has(id)) scopes.set(id, createProjectStore(id));
    return scopes.get(id)!;
  });
  applicationStore.setState(applicationStore.getInitialState(), true);
});
test("only an accepted closed Project snapshot clears its retained windows", async () => {
  const scope = projectScopes.scope("A") as ReturnType<typeof createProjectStore>;
  const other = projectScopes.scope("B") as ReturnType<typeof createProjectStore>;
  const key = JSON.stringify(["session", "codex", "provider", "workspace"]);
  for (const project of [scope, other]) {
    publishHistory(project, key, () => ({ ...createHistorySnapshot(), snapshotGeneration: 1, loadedPages: 1 }));
    retainHistoryWindow(project, key);
  }
  host.invoke.mockResolvedValueOnce(snapshot("A", 5))
    .mockResolvedValueOnce({ ...snapshot("A", 4), status: "closed", lifecyclePhase: "Inactive" })
    .mockResolvedValueOnce({ ...snapshot("A", 6), status: "blocked", lifecyclePhase: "Closing" })
    .mockResolvedValueOnce({ ...snapshot("A", 7), status: "closed", lifecyclePhase: "Inactive" });
  await readProjectPreparation("A");
  await readProjectPreparation("A");
  await readProjectPreparation("A");
  expect(scope.store.getState().sessions.histories[key]).toBeDefined();
  await readProjectPreparation("A");
  expect(scope.store.getState().sessions.histories[key]).toBeUndefined();
  expect(other.store.getState().sessions.histories[key]).toBeDefined();
});
afterEach(async () => { await cleanup(); clearMocks(); vi.unstubAllGlobals(); });
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
function project(id: string): Project {
  return { id, name: id, available: true, sourcePath: `/source/${id}`, managementPath: `/managed/${id}`, sdablePath: `/managed/${id}`, gitStatus: "existing" };
}
function applicationReady() {
  return { ...snapshot("application", 1), projectId: null, projectSourcePath: null, projectManagementPath: null, lifecyclePhase: "Running" as const };
}
test("an acknowledged new request cannot make an old active cache ready", async () => {
  const old = { ...snapshot("A", 30), requestId: "old" };
  const incoming = { ...snapshot("A", 0), requestId: "new", status: "preparing" as const, lifecyclePhase: "Preparing" as const };
  applicationStore.setState({ preparation: { ...applicationStore.getState().preparation, application: applicationReady(), projects: { A: old } } });
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return Promise.resolve(incoming);
    if (command === "get_project_preparation") return Promise.resolve(incoming);
    throw new Error(command);
  });
  const h = reader(); await h.render(); await h.act(() => {});
  expect((await h.render()).projectReady).toBe(false);
});
test("new opening keeps its ordered progress despite late old events", async () => {
  const old = { ...snapshot("A", 30), requestId: "old", lifecyclePhase: "Activating" as const, status: "preparing" as const };
  const preparing = { ...snapshot("A", 32), requestId: "new", lifecyclePhase: "Preparing" as const, status: "preparing" as const };
  const active = { ...snapshot("A", 34), requestId: "new" };
  const b = snapshot("B", 80);
  applicationStore.setState({ preparation: { ...applicationStore.getState().preparation, application: applicationReady(), projects: { A: old, B: b } } });
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project" || command === "get_project_preparation") return Promise.resolve(preparing);
    throw new Error(command);
  });
  const h = reader(); await h.render(); await h.act(() => {});
  expect((await h.render()).project?.requestId).toBe("new");
  expect((await h.render()).projectReady).toBe(false);
  await h.emit(active); await h.emit(old);
  expect((await h.render()).projectReady).toBe(true);
  expect((await h.render()).project?.revision).toBe(34);
  expect(applicationStore.getState().preparation.projects.B).toEqual(b);
});
test("late prepare response cannot replace the acknowledged retry request", async () => {
  const oldResponse = deferred<PreparationSnapshot>();
  const blocked = { ...snapshot("A", 2), requestId: "old", status: "blocked" as const };
  const active = { ...snapshot("A", 3), requestId: "new" };
  applicationStore.setState({ preparation: { ...applicationStore.getState().preparation, application: applicationReady() } });
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return oldResponse.promise;
    if (command === "retry_project_preparation") return Promise.resolve(active);
    throw new Error(command);
  });
  const h = reader(); await h.render(); await h.act(() => {});
  await h.emit(blocked);
  expect(await (await h.render()).retryProject("A")).toBe(true);
  expect((await h.render()).projectReady).toBe(true);
  oldResponse.resolve(blocked); await h.act(() => {});
  expect((await h.render()).project?.requestId).toBe("new");
  expect((await h.render()).projectReady).toBe(true);
});
function reader(id: string | null = "A") {
  let attempt = 1;
  const workspace = createWorkspaceStore();
  workspace.selectProject(id);
  function usePreparation() {
    const selected = workspace.store.getState().selectedProjectId;
    return useStoragePreparation(selected, selected ? "/source/" + selected : null, selected ? "/managed/" + selected : null, attempt);
  }
  let view: RenderHookResult<ReturnType<typeof usePreparation>, unknown> | undefined;
  async function render() {
    if (view) await view.rerender();
    else view = await renderHook(usePreparation);
    return view.result.current;
  }
  return { render, workspace, act(callback: () => unknown) { return view!.act(callback); },
    open: (target: string | null) => { workspace.selectProject(target); attempt++; return render(); },
    emit: (payload: PreparationSnapshot) => emit("sdable-storage-preparation", payload),
  };
}

test("late Project A preparation belongs to A while B is already published and same-target readers share work", async () => {
  let finish!: (value: PreparationSnapshot) => void;
  const held = new Promise<PreparationSnapshot>(resolve => { finish = resolve; });
  host.invoke.mockImplementation((_command, args) => args.projectId === "A" ? held : Promise.resolve(snapshot("B", 2)));
  const first = readProjectPreparation("A");
  expect(readProjectPreparation("A")).toBe(first);
  await readProjectPreparation("B");
  const b = applicationStore.getState().preparation.projects.B;
  finish(snapshot("A", 1));
  await first;
  expect(applicationStore.getState().preparation.projects.A?.projectId).toBe("A");
  expect(applicationStore.getState().preparation.projects.B).toBe(b);
  expect(host.invoke).toHaveBeenCalledTimes(2);
});
test("a rejected reconciliation keeps old Host facts and an explicit retry recovers", async () => {
  const original = snapshot("A", 1);
  host.invoke.mockResolvedValueOnce(original).mockRejectedValueOnce(new Error("read offline")).mockResolvedValueOnce(snapshot("A", 2));
  await readProjectPreparation("A");
  await expect(readProjectPreparation("A")).rejects.toThrow("read offline");
  expect(applicationStore.getState().preparation.projects.A).toBe(original);
  await readProjectPreparation("A");
  expect(applicationStore.getState().preparation.projects.A?.revision).toBe(2);
});

test("return recovery keeps the page gated on read failure and retries only the read before a new opening", async () => {
  const closed = { ...snapshot("A", 3), status: "closed" as const, lifecyclePhase: "Inactive" as const };
  const failure = new Error("return read failed");
  let failRead = true;
  let prepares = 0;
  applicationStore.setState({ projects: [project("A"), project("B")], preparation: {
    ...applicationStore.getState().preparation, application: applicationReady(), projects: { A: snapshot("A", 1) },
  } });
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return Promise.resolve(snapshot("A", ++prepares === 1 ? 1 : 4));
    if (command === "get_project_preparation") return failRead ? Promise.reject(failure) : Promise.resolve(closed);
    throw new Error(command);
  });
  const h = reader(); await h.render(); await h.act(() => {}); await h.render(); await h.act(() => {});
  const initialPrepare = host.invoke.mock.calls.filter(([command]) => command === "prepare_project").length;
  const reopen = vi.fn(() => { void h.open("A"); });
  (await h.render()).recoverAfterReturn(() => true, reopen);
  await h.act(() => {});
  expect((await h.render()).projectReady).toBe(false);
  expect((await h.render()).readError).toBe(failure);
  expect(reopen).not.toHaveBeenCalled();
  const readsBeforeFocus = host.invoke.mock.calls.filter(([command]) => command === "get_project_preparation").length;
  window.dispatchEvent(new Event("focus")); await h.act(() => {});
  expect(host.invoke.mock.calls.filter(([command]) => command === "get_project_preparation")).toHaveLength(readsBeforeFocus);
  expect((await h.render()).readError).toBe(failure);
  failRead = false;
  expect(await (await h.render()).retryProject("A")).toBe(true);
  await h.act(() => {});
  expect(reopen).toHaveBeenCalledTimes(1);
  expect(host.invoke.mock.calls.filter(([command]) => command === "prepare_project")).toHaveLength(initialPrepare + 1);
  expect(host.invoke.mock.calls.some(([command]) => command === "retry_project_preparation")).toBe(false);
  expect((await h.render()).readError).toBeNull();
});

test.each(["selection changed", "new exit", "still closing", "close failed", "no longer registered"])("return recovery does not reopen when %s", async condition => {
  const held = deferred<PreparationSnapshot>();
  const closed = { ...snapshot("A", 3), status: "closed" as const, lifecyclePhase: "Inactive" as const };
  applicationStore.setState({ projects: [project("A")], preparation: {
    ...applicationStore.getState().preparation, application: applicationReady(), projects: { A: snapshot("A", 1) },
  } });
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return Promise.resolve(snapshot("A", 1));
    if (command === "get_project_preparation") return held.promise;
    throw new Error(command);
  });
  const h = reader(); await h.render(); await h.act(() => {}); await h.render(); await h.act(() => {});
  let valid = true;
  const reopen = vi.fn();
  (await h.render()).recoverAfterReturn(() => valid && applicationStore.getState().projects.some(item => item.id === "A"), reopen);
  if (condition === "selection changed") { valid = false; await h.open("B"); }
  if (condition === "new exit") { valid = false; (await h.render()).cancelReturnRecovery(); }
  if (condition === "no longer registered") applicationStore.setState({ projects: [] });
  held.resolve(condition === "still closing" ? { ...closed, status: "preparing", lifecyclePhase: "Closing" }
    : condition === "close failed" ? { ...closed, status: "blocked", lifecyclePhase: "Closing" } : closed);
  await h.act(() => {});
  expect(reopen).not.toHaveBeenCalled();
  expect(host.invoke.mock.calls.some(([command]) => command === "retry_project_preparation")).toBe(false);
});

test("return recovery observes again after an older in-flight read and rejects a superseded closed snapshot", async () => {
  const oldRead = deferred<PreparationSnapshot>();
  const returnRead = deferred<PreparationSnapshot>();
  const closed = { ...snapshot("A", 3), status: "closed" as const, lifecyclePhase: "Inactive" as const };
  applicationStore.setState({ projects: [project("A")], preparation: {
    ...applicationStore.getState().preparation, application: applicationReady(), projects: { A: snapshot("A", 1) },
  } });
  let reads = 0;
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return Promise.resolve(snapshot("A", 1));
    if (command === "get_project_preparation") return ++reads === 1 ? oldRead.promise : returnRead.promise;
    throw new Error(command);
  });
  const h = reader(); await h.render(); await h.act(() => {}); await h.render();
  void readProjectPreparation("A");
  const reopen = vi.fn();
  (await h.render()).recoverAfterReturn(() => true, reopen);
  oldRead.resolve(snapshot("A", 2)); await h.act(() => {});
  expect(reads).toBe(2);
  await h.emit({ ...closed, revision: 4, status: "preparing", lifecyclePhase: "Closing" });
  returnRead.resolve(closed); await h.act(() => {});
  expect(reopen).not.toHaveBeenCalled();
  expect((await h.render()).projectReady).toBe(false);
  expect((await h.render()).readError).toBeInstanceOf(Error);
});

test("project reads wait for Active even if the preparation status says ready", async () => {
  const activating = { ...snapshot("A", 2), lifecyclePhase: "Activating" as const };
  host.invoke.mockImplementation((command) => Promise.resolve(command === "get_startup_preparation" ? applicationReady() : activating));
  const view = reader();
  await view.render(); await view.act(() => {}); await view.render(); await view.act(() => {});
  expect((await view.render()).projectReady).toBe(false);
  view.emit({ ...activating, revision: 3, lifecyclePhase: "Active" });
  expect((await view.render()).projectReady).toBe(true);
  view.emit({ ...activating, revision: 2 });
  expect((await view.render()).projectReady).toBe(true);
});

test("application activation does not start a project preparation until Running", async () => {
  const activating = { ...applicationReady(), lifecyclePhase: "Activating" as const, status: "ready" as const };
  host.invoke.mockImplementation((command) => Promise.resolve(command === "get_startup_preparation" ? activating : snapshot("A", 1)));
  const view = reader();
  await view.render(); await view.act(() => {}); await view.render(); await view.act(() => {});
  expect(host.invoke.mock.calls.some(([command]) => command === "prepare_project")).toBe(false);
  view.emit({ ...activating, revision: 2, lifecyclePhase: "Running" });
  await view.render(); await view.act(() => {});
  expect(host.invoke.mock.calls.some(([command]) => command === "prepare_project")).toBe(true);
});

test.each(["event", "response", "readback"] as const)("removed %s reconciles registry without accepting an old list or another removal command", async source => {
  const removed = { ...snapshot("A", 2), status: "removed" as const };
  applicationStore.setState({ projects: [project("A"), project("B")], preparation: {
    ...applicationStore.getState().preparation, application: applicationReady(),
  } });
  const old = deferred<Project[]>();
  let lists = 0;
  host.invoke.mockImplementation((command: string) => {
    if (command === "list_projects") return ++lists === 1 ? old.promise : Promise.resolve([project("B")]);
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project" || command === "get_project_preparation") return Promise.resolve(removed);
    throw new Error(`Unexpected ${command}`);
  });
  const observed: string[][] = [];
  const stop = applicationStore.subscribe(state => observed.push(state.projects.map(item => item.name)));
  const listing = refreshRegisteredProjects(); await vi.waitUntil(() => lists === 1);
  const h = reader(source === "response" ? "A" : null);
  await h.render(); await h.act(() => {});
  if (source === "event") await h.emit(removed);
  if (source === "readback") await readProjectPreparation("A");
  expect(applicationStore.getState().preparation.projects.A).toEqual(removed);
  old.resolve([{ ...project("A"), name: "obsolete A" }, project("B")]);
  await listing; await h.act(() => {});
  expect(applicationStore.getState().projects).toEqual([project("B")]);
  expect(observed.flat()).not.toContain("obsolete A");
  expect(lists).toBe(2);
  await h.emit(removed); await h.act(() => {});
  expect(lists).toBe(2);
  expect(host.invoke.mock.calls.some(([command]) => command === "unregister_project")).toBe(false);
  stop();
});

test("a removed registry read failure keeps the opening gate closed and retries only the existing list read", async () => {
  const removed = { ...snapshot("A", 2), status: "removed" as const };
  const failure = new Error("Registry offline");
  applicationStore.setState({ projects: [project("A"), project("B")], preparation: {
    ...applicationStore.getState().preparation, application: applicationReady(),
  } });
  let lists = 0;
  host.invoke.mockImplementation((command: string) => {
    if (command === "list_projects") return ++lists === 1 ? Promise.reject(failure) : Promise.resolve([project("B")]);
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return Promise.resolve(removed);
    throw new Error(`Unexpected ${command}`);
  });
  const h = reader(); await h.render(); await h.act(() => {});
  expect((await h.render()).project).toEqual(removed);
  expect((await h.render()).projectReady).toBe(false);
  expect((await h.render()).readError).toBe(failure);
  expect(applicationStore.getState().projects.map(item => item.id)).toEqual(["A", "B"]);
  expect(await (await h.render()).retryProject("A")).toBe(true);
  expect(applicationStore.getState().projects).toEqual([project("B")]);
  expect((await h.render()).readError).toBeNull();
  expect(host.invoke.mock.calls.filter(([command]) => command === "prepare_project")).toHaveLength(1);
  expect(host.invoke.mock.calls.some(([command]) => command === "retry_project_preparation" || command === "unregister_project")).toBe(false);
});

test("old ready facts cannot admit a new opening and late removed A cannot acknowledge or deselect B", async () => {
  const a = deferred<PreparationSnapshot>(), bOpen = deferred<PreparationSnapshot>(), bReopen = deferred<PreparationSnapshot>();
  const b = snapshot("B", 1);
  applicationStore.setState({ projects: [project("A"), project("B")], preparation: {
    ...applicationStore.getState().preparation, application: applicationReady(), projects: { A: snapshot("A", 1), B: b },
  } });
  let bRequests = 0;
  host.invoke.mockImplementation((command: string, args?: { projectId: string }) => {
    if (command === "list_projects") return Promise.resolve([project("B")]);
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return args?.projectId === "A" ? a.promise : ++bRequests === 1 ? bOpen.promise : bReopen.promise;
    throw new Error(`Unexpected ${command}`);
  });
  const h = reader();
  expect((await h.render()).projectReady).toBe(false);
  await h.act(() => {}); expect((await h.render()).projectReady).toBe(false);
  expect((await h.open("B")).projectReady).toBe(false);
  bOpen.resolve(b);
  await h.act(() => {}); expect((await h.render()).projectReady).toBe(true);
  await h.open(null);
  expect((await h.open("B")).projectReady).toBe(false);
  await h.emit(b); expect((await h.render()).projectReady).toBe(false);
  a.resolve({ ...snapshot("A", 2), status: "removed" }); await h.act(() => {});
  expect(h.workspace.store.getState().selectedProjectId).toBe("B");
  expect((await h.render()).project).toBe(b);
  expect((await h.render()).projectReady).toBe(false);
  bReopen.resolve(b); await h.act(() => {});
  expect((await h.render()).projectReady).toBe(true);
  expect(h.workspace.store.getState().selectedProjectId).toBe("B");
});

test("blocked Host facts remain visible without automatic work retry; explicit retry observes the same request", async () => {
  const blocked: PreparationSnapshot = { ...snapshot("A", 2), status: "blocked",
    error: { code: 24117, data: { errorId: "original-removal-error" }, message: "Original removal failed" } };
  applicationStore.setState({ projects: [project("A")], preparation: {
    ...applicationStore.getState().preparation, application: applicationReady(), projects: { A: snapshot("A", 1) },
  } });
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project" || command === "get_project_preparation") return Promise.resolve(blocked);
    if (command === "retry_project_preparation") return Promise.resolve({ ...blocked, revision: 3, status: "preparing", error: null });
    throw new Error(`Unexpected ${command}`);
  });
  const h = reader(); await h.render(); await h.act(() => {});
  expect((await h.render()).project).toBe(blocked);
  expect((await h.render()).projectReady).toBe(false);
  await h.emit(blocked); await h.render();
  window.dispatchEvent(new Event("focus")); await h.act(() => {}); await h.render();
  expect(host.invoke.mock.calls.filter(([command]) => command === "prepare_project")).toHaveLength(1);
  expect(host.invoke.mock.calls.some(([command]) => command === "retry_project_preparation")).toBe(false);
  expect((await h.render()).project?.error).toBe(blocked.error);
  expect(await (await h.render()).retryProject("A")).toBe(true);
  expect((await h.render()).project?.requestId).toBe(blocked.requestId);
  expect((await h.render()).project?.status).toBe("preparing");
  await h.emit(snapshot("A", 4)); await h.render();
  expect(host.invoke.mock.calls.filter(([command]) => command === "prepare_project")).toHaveLength(1);
  expect(host.invoke.mock.calls.filter(([command]) => command === "retry_project_preparation")).toHaveLength(1);
  expect((await h.render()).projectReady).toBe(true);
});

test.each([
  ["success", "open"], ["failure", "open"], ["success", "retry"],
] as const)("a disposed opening finishing with %s cannot consume a later %s failure after an intervening completion", async (outcome, action) => {
  const old = deferred<PreparationSnapshot>(), current = deferred<PreparationSnapshot>(), retry = deferred<PreparationSnapshot>();
  const ready = snapshot("A", 2), b = snapshot("B", 2);
  const failure = new Error("Current opening rejected");
  applicationStore.setState({ preparation: { ...applicationStore.getState().preparation, application: applicationReady() } });
  let opens = 0;
  host.invoke.mockImplementation((command: string, args?: { projectId: string }) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "get_project_preparation") return Promise.resolve(args?.projectId === "B" ? b : ready);
    if (command === "prepare_project") {
      if (args?.projectId === "B") return Promise.resolve(b);
      return ++opens === 1 ? old.promise : opens === 2 ? Promise.resolve(ready) : current.promise;
    }
    if (command === "retry_project_preparation") return ++retries === 1 && action === "retry" ? current.promise : retry.promise;
    throw new Error(`Unexpected ${command}`);
  });
  let retries = 0;
  const h = reader(); await h.render(); await h.act(() => {});
  await h.open("B"); await h.act(() => {});
  expect((await h.render()).projectReady).toBe(true);
  await h.open("A"); await h.act(() => {});
  expect((await h.render()).projectReady).toBe(true);
  const retryingCurrent = action === "retry" ? (await h.render()).retryProject("A") : null;
  if (action === "open") { await h.open("B"); await h.act(() => {}); await h.open("A"); await h.act(() => {}); }
  expect((await h.render()).projectReady).toBe(action === "retry");
  if (outcome === "success") old.resolve(snapshot("A", 1));
  else old.reject(new Error("Disposed opening rejected"));
  await h.act(() => {});
  expect((await h.render()).project).toEqual(ready);
  expect((await h.render()).readError).toBeNull();
  current.reject(failure); await h.act(() => {});
  if (retryingCurrent) expect(await retryingCurrent).toBe(false);
  expect((await h.render()).readError).toBe(failure);
  expect((await h.render()).projectReady).toBe(action === "retry");
  expect(applicationStore.getState().preparation.projects.B).toEqual(b);
  expect(opens).toBe(action === "retry" ? 2 : 3);
  expect(retries).toBe(action === "retry" ? 1 : 0);
  const retrying = (await h.render()).retryProject("A");
  expect((await h.render()).readError).toBeNull();
  expect((await h.render()).projectReady).toBe(action === "retry");
  retry.resolve(snapshot("A", 3)); expect(await retrying).toBe(true);
  expect((await h.render()).projectReady).toBe(true);
  expect(retries).toBe(action === "retry" ? 2 : 1);
});

test.each([true, false])("rejected preparation without a blocked event retains failure with old ready=%s and explicitly retries", async oldReady => {
  const failure = new Error("Preparation command rejected");
  const retry = deferred<PreparationSnapshot>();
  applicationStore.setState({ preparation: { ...applicationStore.getState().preparation,
    application: applicationReady(), projects: oldReady ? { A: snapshot("A", 1) } : {},
  } });
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return Promise.reject(failure);
    if (command === "get_project_preparation") return Promise.resolve(oldReady ? snapshot("A", 1) : null);
    if (command === "retry_project_preparation") return retry.promise;
    throw new Error(`Unexpected ${command}`);
  });
  const h = reader(); await h.render(); await h.act(() => {});
  window.dispatchEvent(new Event("focus")); await h.act(() => {});
  expect((await h.render()).readError).toBe(failure);
  expect((await h.render()).project?.status ?? null).toBe(oldReady ? "ready" : null);
  expect((await h.render()).projectReady).toBe(false);
  expect(host.invoke.mock.calls.filter(([command]) => command === "prepare_project")).toHaveLength(1);
  expect(host.invoke.mock.calls.some(([command]) => command === "retry_project_preparation")).toBe(false);
  const retrying = (await h.render()).retryProject("A");
  expect((await h.render()).readError).toBeNull();
  expect((await h.render()).projectReady).toBe(false);
  retry.resolve(snapshot("A", 2)); await retrying;
  expect((await h.render()).projectReady).toBe(true);
});

test("retrying a snapshot read failure never replays preparation", async () => {
  const failure = new Error("Snapshot offline");
  const ready = snapshot("A", 1);
  applicationStore.setState({ preparation: { ...applicationStore.getState().preparation, application: applicationReady() } });
  let reads = 0;
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return Promise.resolve(ready);
    if (command === "get_project_preparation") return ++reads === 1 ? Promise.reject(failure) : Promise.resolve(ready);
    throw new Error(`Unexpected ${command}`);
  });
  const h = reader(); await h.render(); await h.act(() => {});
  await h.render(); window.dispatchEvent(new Event("focus")); await h.act(() => {});
  expect((await h.render()).readError).toBe(failure);
  expect(await (await h.render()).retryProject("A")).toBe(true);
  expect((await h.render()).readError).toBeNull();
  expect((await h.render()).projectReady).toBe(true);
  expect(reads).toBe(2);
  expect(host.invoke.mock.calls.filter(([command]) => command === "prepare_project")).toHaveLength(1);
  expect(host.invoke.mock.calls.some(([command]) => command === "retry_project_preparation")).toBe(false);
});

test.each([
  [null, "preparing"], ["A", "preparing"], [null, "ready"], ["A", "ready"],
] as const)("application snapshot read failure retries its reader with selected=%s and status=%s", async (selected, status) => {
  const failure = new Error("Application snapshot offline");
  const original = { ...applicationReady(), status };
  const recovered = { ...original, revision: 2 };
  applicationStore.setState({ preparation: { ...applicationStore.getState().preparation, application: original } });
  let reads = 0;
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return ++reads === 2 ? Promise.reject(failure) : Promise.resolve(reads > 2 ? recovered : original);
    if (command === "prepare_project" || command === "get_project_preparation") return Promise.resolve(snapshot("A", 1));
    throw new Error(`Unexpected ${command}`);
  });
  const h = reader(selected); await h.render(); await h.act(() => {}); await h.render();
  window.dispatchEvent(new Event("focus")); await h.act(() => {});
  expect((await h.render()).readError).toBe(failure);
  expect((await h.render()).application).toEqual(original);
  const before = host.invoke.mock.calls.length;
  expect(await (selected ? (await h.render()).retryProject(selected) : (await h.render()).retryApplication())).toBe(true);
  expect(host.invoke.mock.calls.slice(before)).toEqual([["get_startup_preparation"]]);
  expect((await h.render()).readError).toBeNull();
  expect((await h.render()).application).toEqual(recovered);
  expect(host.invoke.mock.calls.some(([command]) => String(command).startsWith("retry_"))).toBe(false);
});

test.each(["A", "B"])("a successful retry acknowledges a rejected open but its later response cannot confirm a new opening of %s", async target => {
  const failure = { code: 24117, data: { errorId: "original-removal-error" }, message: "Original removal failed" };
  const blocked: PreparationSnapshot = { ...snapshot("A", 2), phase: "Remove", status: "blocked", error: failure };
  const oldRetry = deferred<PreparationSnapshot>(), newOpen = deferred<PreparationSnapshot>();
  applicationStore.setState({ projects: [project("A"), project("B")], preparation: {
    ...applicationStore.getState().preparation, application: applicationReady(), projects: { B: snapshot("B", 1) },
  } });
  let opens = 0, retries = 0;
  host.invoke.mockImplementation((command: string) => {
    if (command === "get_startup_preparation") return Promise.resolve(applicationReady());
    if (command === "prepare_project") return ++opens === 1 ? Promise.reject(failure) : newOpen.promise;
    if (command === "retry_project_preparation") return ++retries === 1 ? Promise.resolve(snapshot("A", 3)) : oldRetry.promise;
    throw new Error(`Unexpected ${command}`);
  });
  const h = reader(); await h.render(); await h.act(() => {});
  await h.emit(blocked);
  expect((await h.render()).projectReady).toBe(false);
  expect((await h.render()).readError).toBe(failure);
  expect(await (await h.render()).retryProject("A")).toBe(true);
  expect((await h.render()).readError).toBeNull();
  expect((await h.render()).projectReady).toBe(true);

  await h.emit({ ...blocked, revision: 4 });
  const retrying = (await h.render()).retryProject("A");
  await h.open(null);
  expect((await h.open(target)).projectReady).toBe(false);
  oldRetry.resolve(snapshot("A", 5)); await retrying;
  expect(h.workspace.store.getState().selectedProjectId).toBe(target);
  expect((await h.render()).projectReady).toBe(false);
  newOpen.resolve(snapshot(target, 5)); await h.act(() => {});
  expect((await h.render()).projectReady).toBe(true);
  expect(host.invoke.mock.calls.filter(([command]) => command === "retry_project_preparation")).toHaveLength(2);
});
