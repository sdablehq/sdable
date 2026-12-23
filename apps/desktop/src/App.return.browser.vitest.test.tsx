import { afterEach, expect, test, vi } from "vitest";
import { act, useEffect, type ReactNode } from "react";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { applicationStore } from "./state/application/applicationStore";
import { createWorkspaceStore } from "./state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "./state/workspace/useWorkspaceStore";
import type { PreparationSnapshot } from "./types/storage";
import type { ProjectOpeningIdentity, ProjectOpeningReadResult } from "./features/projects/projectOpeningRead";
import { AppUpdatePanel } from "./features/settings/AppUpdatePanel";
import { startUpdateIntent, finishUpdateIntent } from "./features/settings/updateReturnIntent";

const host = vi.hoisted(() => ({ calls: [] as string[], reads: 0, failRead: false, closed: false, exit: true, exitId: 71000,
  startup: null as PreparationSnapshot | null, retry: null as PreparationSnapshot | null,
  heldPrepare: null as Promise<PreparationSnapshot> | null,
  heldRead: null as Promise<unknown> | null,
  update: false, returnUpdates: 0, updateClose: false, refusal: false, quiescing: false, confirmation: false }));
const project = { id: "return-A", name: "A", available: true, sourcePath: "/A", managementPath: "/A/.sdable", sdablePath: "/A/.sdable", gitStatus: "existing" } as const;
const snap = (revision: number, closed = false): PreparationSnapshot => ({ requestId: closed ? "close" : "open", revision,
  scope: "project", projectId: project.id, projectSourcePath: project.sourcePath, projectManagementPath: project.managementPath,
  status: closed ? "closed" : "ready", lifecyclePhase: closed ? "Inactive" : "Active", phase: "Ready", startedAtMs: 1, finishedAtMs: 2, error: null });
const app = (): PreparationSnapshot => ({ ...snap(1), projectId: null, projectSourcePath: null, projectManagementPath: null, lifecyclePhase: "Running" });
const exit = { requestId: "71001", revision: 1, phase: "awaitingDecision" as const, steps: [], agentTurnCount: 0, processCount: 0, previewCount: 0, projectCount: 1, blockers: [], failures: [], notices: [] };

vi.mock("./lib/desktop", async (original) => ({ ...await original<typeof import("./lib/desktop")>(),
  isDesktopShellAvailable: () => true,
  invoke: async (command: string) => {
    host.calls.push(command);
    if (command === "get_startup_preparation") return host.startup ?? app();
    if (command === "retry_startup_preparation" && host.retry) return host.retry;
    if (command === "request_preparation_exit") return null;
    if (command === "start_workspace_agent_discovery") return null;
    if (command === "prepare_project") { if (host.closed && host.refusal) throw { kind: "notAdmitted", reason: "applicationClosing" }; return host.heldPrepare ?? snap(host.closed ? 4 : 1); }
    if (command === "get_project_preparation") { host.reads++; if (host.heldRead) return host.heldRead; if (host.failRead) throw new Error("读取失败"); return host.quiescing ? { ...snap(3), status: "preparing", lifecyclePhase: "Quiescing" } : snap(3, host.closed); }
    if (command === "get_app_update") return { phase: "ready", disabledReason: null, version: "2", downloaded: 1, total: 1, error: null, confirmation: null, check: { phase: "current", version: null, error: null } };
    if (command === "install_app_update") {
      if (host.confirmation) return { phase: "awaitingConfirmation", confirmation: { operationId: "u", revision: 1, scopeDigest: "s", projectCount: 1, agentTurnCount: 0, processCount: 0, previewCount: 0 } };
      host.closed = !host.quiescing;
      await emit("sdable-storage-preparation", host.quiescing ? { ...snap(3), status: "preparing", lifecyclePhase: "Quiescing" } : snap(3, true));
      throw new Error("更新停止失败");
    }
    if (command === "cancel_app_update_confirmation") return {};
    if (command === "return_from_app_update") { host.returnUpdates += 1; return null; }
    throw new Error(`Unexpected ${command}`);
  },
  getAppExitRequest: async () => {
    host.calls.push("get_exit");
    if (host.updateClose) return {
      ...exit, requestId: String(host.exitId), phase: "failed", closeIntent: "update", closeStage: "closing",
      notices: ["Project A still closing"],
      diagnostics: [{ code: 70041, message: "Project close failed", data: { errorId: "recovered-close", context: { projectId: "return-A" }, sources: [] } }],
    };
    return host.exit ? { ...exit, requestId: String(host.exitId) } : null;
  },
  returnFromAppUpdate: async () => { host.calls.push("return_from_app_update"); host.returnUpdates += 1; return null; },
  resolveAppExit: async (_id: string, confirmed: boolean) => { host.calls.push(`resolve:${confirmed}`); host.exit = false; return null; },
  getNodeRuntimeStatus: async () => ({}),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ ask: async () => false }));
vi.mock("./lib/scenarioPreview", () => ({ getScenarioInitialProject: () => host.startup ? null : project }));
vi.mock("./features/projects/projectDiscussionRailOrder", () => ({ subscribeProjectDiscussionRailOrder: () => () => {} }));
vi.mock("./lib/startupRuntime", () => ({ startupRuntime: { start: () => {} } }));
vi.mock("./features/projects/ProjectWindowLayoutProvider", () => ({ ProjectWindowLayoutProvider: ({ children }: { children: ReactNode }) => children }));
vi.mock("./features/projects/ProjectEntry", () => ({ ProjectEntry: ({ selectedProject, openingIdentity, onOpeningRead }: { selectedProject: unknown; openingIdentity: ProjectOpeningIdentity | null; onOpeningRead: (result: ProjectOpeningReadResult) => void }) => {
  useEffect(() => { if (openingIdentity) for (const read of ["workspace", "semantics", "Draft", "Running", "Ready", "Done"] as const) onOpeningRead({ identity: openingIdentity, read, error: null }); }, [openingIdentity]);
  return <div data-testid="entry">{selectedProject ? "项目页面" : "项目列表"}{host.update && Boolean(selectedProject) && <AppUpdatePanel locale="zh-CN" />}</div>;
} }));

import App from "./App";

let container: HTMLElement;
afterEach(async () => {
  await cleanup();
  clearMocks();
  host.startup = null;
  host.retry = null;
  host.heldPrepare = null;
  host.heldRead = null;
  host.update = false;
  host.returnUpdates = 0;
  host.updateClose = false;
  host.refusal = false;
  host.quiescing = false;
  host.confirmation = false;
});
async function mountApp() {
  mockIPC(() => undefined, { shouldMockEvents: true });
  const workspace = createWorkspaceStore();
  ({ container } = await render(<WorkspaceStoreContext.Provider value={workspace}><App /></WorkspaceStoreContext.Provider>));
}
function until(predicate: () => boolean) {
  return vi.waitUntil(predicate, { timeout: 1_000, interval: 10 });
}
function button(label: string) { return [...document.body.querySelectorAll("button")].find(item => item.textContent?.trim() === label); }

const running = import.meta.env.VITE_SDABLE_REVIEW_RUNNING;
const blocked = import.meta.env.VITE_SDABLE_REVIEW_BLOCKED;
if (running) test("Host Running opens Projects without activating a registered project", async () => {
  host.calls = []; host.exit = false;
  host.startup = JSON.parse(running);
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await until(() => container.querySelector('[data-testid="entry"]')?.textContent === "项目列表");
  expect(host.calls).toContain("get_startup_preparation");
  expect(host.calls).not.toContain("prepare_project");
});

if (blocked) test("Host activation failure keeps diagnostics, retry and exit in the startup dialog", async () => {
  const snapshots: { blocked: PreparationSnapshot; retried: PreparationSnapshot } = JSON.parse(blocked);
  host.calls = []; host.exit = false;
  host.startup = snapshots.blocked; host.retry = snapshots.retried;
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await until(() => Boolean(button("重试")));
  expect(document.body.textContent).toContain("启用业务失败");
  expect(document.body.textContent).toContain(snapshots.blocked.error!.message);
  expect(container.querySelector('[data-testid="entry"]')).toBeNull();
  button("重试")!.click();
  await until(() => applicationStore.getState().preparation.application?.requestId === snapshots.retried.requestId);
  expect(host.calls).toContain("retry_startup_preparation");
  expect(container.querySelector('[data-testid="entry"]')).toBeNull();
  button("退出 Sdable")!.click();
  await until(() => host.calls.includes("request_preparation_exit"));
  expect(host.calls).not.toContain("prepare_project");
});

test("Opening a project shows shared busy styling without disabling the return action", async () => {
  host.calls = []; host.failRead = false; host.closed = false; host.exit = false;
  let completePreparation!: (value: PreparationSnapshot) => void;
  host.heldPrepare = new Promise(resolve => { completePreparation = resolve; });
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  try {
    await until(() => host.calls.includes("prepare_project") && Boolean(button("返回项目列表")));
    const progress = button("进行中…");
    expect(progress?.disabled).toBe(true);
    expect(progress?.getAttribute("data-action-busy")).toBe("true");
    expect(progress?.closest('[role="status"]')).not.toBeNull();
    progress?.focus();
    expect(document.activeElement).not.toBe(progress);
    expect(button("返回项目列表")?.disabled).toBe(false);

    completePreparation(snap(1));
    await until(() => !button("进行中…") && container!.querySelector('[data-testid="entry"]')?.textContent === "项目页面");
  } finally {
    completePreparation(snap(1));
  }
});

test("Git write wait events leave the current project layout alone", async () => {
  host.calls = []; host.failRead = false; host.closed = false; host.exit = false;
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await until(() => container!.querySelector('[data-testid="entry"]')?.textContent === "项目页面");

  const entry = container!.querySelector('[data-testid="entry"]')!;
  const shell = container!.querySelector(".app-shell")!;
  const top = entry.getBoundingClientRect().top;
  const children = [...shell.children];
  const waits = [
    { waitId: "first", status: "waiting", queuePosition: 1 },
    { waitId: "second", status: "waiting", queuePosition: 2 },
    { waitId: "first", status: "settled" },
    { waitId: "second", status: "waiting", queuePosition: 1 },
    { waitId: "second", status: "settled" },
  ];

  for (const wait of waits) {
    await act(() => emit("sdable-git-write-wait", { gitWriteWait: { kind: "lease", ...wait } }));
    expect([...shell.children]).toEqual(children);
    expect(entry.getBoundingClientRect().top).toBe(top);
  }
});

test("App exit return reads the current project, retries only the read and creates a fresh opening", async () => {
  host.calls = []; host.reads = 0; host.failRead = false; host.closed = false; host.exit = true; host.exitId++;
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await until(() => Boolean(button("返回应用")) && host.calls.includes("prepare_project"));
  host.closed = true; host.failRead = true;
  button("返回应用")!.click();
  await until(() => document.body.textContent!.includes("读取失败"));
  expect(host.calls.filter(call => call === "prepare_project")).toHaveLength(1);
  expect(host.calls).toContain("resolve:false");
  host.failRead = false;
  button("重试")!.click();
  await until(() => host.calls.filter(call => call === "prepare_project").length === 2);
  await until(() => container!.textContent!.includes("项目页面"));
  expect(host.calls.filter(call => call === "get_project_preparation")).toHaveLength(2);
  expect(host.calls).not.toContain("retry_project_preparation");
});

test("an update-owned close is readback and does not open the exit dialog", async () => {
  host.calls = []; host.reads = 0; host.failRead = false; host.closed = false; host.exit = false; host.exitId++;
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await emit("sdable-app-exit-requested", {
    ...exit, requestId: String(host.exitId), phase: "stoppingWork",
    closeIntent: "update", closeStage: "closing",
  });
  await until(() => document.querySelector('[role="dialog"]')?.textContent?.includes("正在检查并清理受管资源") === true);
  expect(container!.querySelector(".app-shell")!.children).toHaveLength(1);
  expect(container!.textContent).not.toContain("正在检查并清理受管资源");
  expect(button("返回应用")).toBeUndefined();
  expect(applicationStore.getState().exit.request).toBeNull();
});

test("a rebuilt interface restores an update-owned close, its responsibility and return entry", async () => {
  host.calls = []; host.reads = 0; host.failRead = false; host.closed = false; host.exit = false; host.updateClose = true; host.exitId++;
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await until(() => host.calls.includes("prepare_project") && Boolean(button("返回应用")));
  expect(applicationStore.getState().updateClose?.closeStage).toBe("closing");
  const updateDialog = button("返回应用")!.closest('[role="dialog"]');
  expect(updateDialog?.textContent).not.toContain("Project A still closing");
  expect(updateDialog?.textContent).toContain("Project close failed");
  updateDialog?.querySelector<HTMLButtonElement>('button[aria-label="进度详情"]')?.click();
  await until(() => Boolean(updateDialog?.textContent?.includes("Project A still closing")));
  expect(container!.textContent).not.toContain("Project A still closing");
  button("返回应用")!.click();
  await until(() => host.returnUpdates === 1);
  await until(() => applicationStore.getState().updateClose === null);
  await until(() => container!.textContent!.includes("项目页面"));
  expect(host.calls).toContain("return_from_app_update");
});

test("a new exit request prevents the preceding App return callback from reopening", async () => {
  host.calls = []; host.reads = 0; host.failRead = false; host.closed = false; host.exit = true; host.exitId++;
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await until(() => Boolean(button("返回应用")) && host.calls.includes("prepare_project"));
  let finish!: (value: PreparationSnapshot) => void;
  host.heldRead = new Promise(resolve => { finish = resolve; });
  host.closed = true;
  button("返回应用")!.click();
  await until(() => host.reads === 1);
  host.exitId++;
  await emit("sdable-app-exit-requested", { ...exit, requestId: String(host.exitId) });
  await until(() => Boolean(button("返回应用")));
  await act(async () => { finish(snap(3, true)); });
  expect(host.calls.filter(call => call === "prepare_project")).toHaveLength(1);
});

test.each(["opened", "refused", "quiescing", "read failure"] as const)("update failure and explicit App return: %s", async outcome => {
  host.calls = []; host.reads = 0; host.failRead = false; host.closed = false; host.exit = false; host.update = true;
  host.refusal = outcome === "refused"; host.quiescing = outcome === "quiescing";
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await until(() => Boolean(button("更新并重启")) && host.calls.includes("prepare_project"));
  button("更新并重启")!.click();
  await until(() => Boolean(button("返回应用")));
  expect(host.calls.filter(call => call === "prepare_project")).toHaveLength(1);
  if (outcome === "read failure") host.failRead = true;
  button("返回应用")!.click();
  await until(() => host.returnUpdates === 1);
  expect(host.calls).toContain("return_from_app_update");
  await until(() => host.reads >= 1);
  if (outcome === "read failure") {
    await until(() => document.body.textContent!.includes("读取失败"));
    expect(host.calls.filter(call => call === "prepare_project")).toHaveLength(1);
    host.failRead = false;
    button("重试")!.click();
  }
  if (outcome === "quiescing") {
    await until(() => document.body.textContent!.includes("正在收束项目工作"));
    expect(host.calls.filter(call => call === "prepare_project")).toHaveLength(1);
  } else {
    await until(() => host.calls.filter(call => call === "prepare_project").length === 2);
    if (outcome === "refused") await until(() => document.body.textContent!.includes("应用正在退出或安装更新，本次操作未执行"));
    else await until(() => container!.textContent!.includes("项目页面"));
  }
});

test("cancelling installation confirmation does not create a return intent", async () => {
  host.calls = []; host.reads = 0; host.failRead = false; host.closed = false; host.exit = false; host.update = true; host.confirmation = true;
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await until(() => Boolean(button("更新并重启")) && host.calls.includes("prepare_project"));
  await act(async () => { button("更新并重启")!.click(); });
  await until(() => host.calls.includes("cancel_app_update_confirmation"));
  expect(button("返回应用")).toBeUndefined();
  expect(host.reads).toBe(0);
});

test("a later update intent invalidates an earlier return read", async () => {
  host.calls = []; host.reads = 0; host.failRead = false; host.closed = false; host.exit = false; host.update = true;
  applicationStore.setState(applicationStore.getInitialState(), true);
  await mountApp();
  await until(() => Boolean(button("更新并重启")) && host.calls.includes("prepare_project"));
  button("更新并重启")!.click();
  await until(() => Boolean(button("返回应用")));
  let finish!: (value: PreparationSnapshot) => void;
  host.heldRead = new Promise(resolve => { finish = resolve; });
  button("返回应用")!.click();
  await until(() => host.reads === 1);
  const next = startUpdateIntent();
  await act(async () => { finish(snap(3, true)); });
  expect(host.calls.filter(call => call === "prepare_project")).toHaveLength(1);
  finishUpdateIntent(next);
});
