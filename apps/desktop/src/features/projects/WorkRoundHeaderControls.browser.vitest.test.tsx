import { afterAll, afterEach, beforeAll, expect, test, vi } from "vitest";
import { changeDetailReads } from "../../actions/sharedChangeDetailReads";
import { getProjectionSignal } from "../../actions/subscriptions";
import { createProjectStore } from "../../state/project/projectStore";
import { clearMocks, mockIPC as installIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import type { invoke } from "@tauri-apps/api/core";
import { OrchestrationControls } from "../orchestration/OrchestrationControls";
import { useWorkRoundProjection } from "./useWorkRoundProjection";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import type { WorkflowControl } from "../../lib/desktop";
import { ChangeWorkspaceSurface } from "./ChangeWorkspaceSurface";
import { WorkRoundProgress, WorkRoundHistoryDiagnostic } from "./WorkRoundProgress";
import { WorkRoundHeaderControls } from "./WorkRoundHeaderControls";
import { WorkRoundControlContext, useWorkRoundControl } from "./WorkRoundControlContext";
import { useWorkRoundHistory } from "./useWorkRoundHistory";
import type { WorkRoundControl } from "./useWorkRoundProjection";
import "../../styles/button-surfaces.scss";

let respond: Parameters<typeof installIPC>[0] = () => 0;
beforeAll(() => {
  installIPC((command, args) => respond(command, args), { shouldMockEvents: true });
});
afterAll(clearMocks);

function mockIPC(handler: typeof respond) {
  respond = handler;
}

const t = locales["zh-CN"];
const stopChangeSessions = "停止此 Change 的会话和运行资源";

function VisibleWorkRoundProgress() {
  const { scope, value } = useWorkRoundControl();
  const history = useWorkRoundHistory(scope?.projectId, scope?.changeId);
  return <><WorkRoundHistoryDiagnostic t={t} history={history} /><WorkRoundProgress t={t} history={history} control={value} onOpenSession={() => {}} /></>;
}

let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   container = undefined; vi.restoreAllMocks(); respond = () => 0; });

const projection = (playing: boolean, reason: string | null, updatedAtMs = 1): WorkflowControl => ({
  changeId: "change",
  playing,
  ...(reason ? { reason } : {}),
  updatedAtMs,
});

function control(input: { value?: WorkflowControl | null; error?: unknown; busy?: boolean; stopping?: boolean; stopError?: unknown }): WorkRoundControl {
  return {
    value: input.value ?? null,
    error: input.error ?? null,
    busy: input.busy ?? false,
    stopping: input.stopping ?? false,
    stopError: input.stopError ?? null,
    toggle: vi.fn(async () => {}),
    stopExecution: vi.fn(async () => {}),
  };
}

async function render(controlValue: WorkRoundControl) {
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<WorkRoundControlContext.Provider value={controlValue}><WorkRoundHeaderControls locale="zh-CN" t={t} /></WorkRoundControlContext.Provider>, { container: container! });
  const button = (label: string) => [...container!.querySelectorAll<HTMLButtonElement>("button")].find(node => node.textContent === label || node.getAttribute("aria-label") === label);
  return { button, container };
}

test("Header 区分普通色推进切换和红色方块的 Change 暂停", async () => {
  const value = control({ value: projection(true, null) });
  const ui = await render(value);
  expect(ui.button(t.workRoundPause)).toBeDefined();
  expect(ui.button(stopChangeSessions)).toBeDefined();
  expect(ui.button(t.stopChange)).toBeUndefined();
  expect(ui.button("停止全部")).toBeUndefined();
  expect(ui.button(t.workRoundPause)?.closest('[role="group"]')?.getAttribute("aria-label")).toBe(t.workRoundControls);
  const toggle = ui.button(t.workRoundPause)!;
  const toggleIcon = toggle.querySelector("svg")!;
  const pause = ui.button(stopChangeSessions)!;
  const pauseIcon = pause.querySelector<SVGSVGElement>("svg.work-round-header__pause-icon")!;
  const red = "rgb(204, 32, 56)";
  ui.container.style.setProperty("--color-danger", red);
  expect(getComputedStyle(pauseIcon).color).toBe(red);
  expect(getComputedStyle(toggleIcon).color).not.toBe(red);
  const pauseBackground = getComputedStyle(pause).backgroundColor;
  const pauseSize = pauseIcon.getBoundingClientRect().width;
  expect(pauseSize).toBe(16);
  expect(toggleIcon.getBoundingClientRect().width).toBe(pauseSize);
  expect(getComputedStyle(toggle).backgroundColor).toBe(pauseBackground);
  expect(pause.closest('[role="group"]')?.getAttribute("aria-label")).toBe("Change 组合停止");
  expect(ui.container.textContent).not.toContain("暂停只影响");
  expect(ui.container.textContent).not.toContain("停止全部覆盖");
  await userEvent.click(ui.button(t.workRoundPause)!);
  expect(value.toggle).toHaveBeenCalledOnce();
  await userEvent.click(ui.button(stopChangeSessions)!);
  expect(value.stopExecution).toHaveBeenCalledOnce();
  const play = (await render(control({ value: projection(false, "humanStopped") }))).button(t.workRoundPlay)!;
  expect(getComputedStyle(play).backgroundColor).toBe(pauseBackground);
  const playIcon = play.querySelector("svg")!;
  expect(playIcon.getBoundingClientRect().width).toBe(pauseSize);
  expect(getComputedStyle(playIcon).color).not.toBe(red);
});

test("已暂停时顶栏显示播放入口并省略原因", async () => {
  const ui = await render(control({ value: projection(false, "noProgress") }));
  expect(ui.button(t.workRoundPlay)).toBeDefined();
  expect(ui.container.textContent).not.toContain(t.workRoundPauseNoProgress);
  expect(ui.container.textContent).not.toContain(t.workRoundOutcomeReady);
});

test("轮次投影读取失败时仍可停止 Change 会话并显示真实失败", async () => {
  const ui = await render(control({ error: new Error("projection unavailable") }));
  expect(ui.button(stopChangeSessions)).toBeDefined();
  expect(ui.button(t.workRoundPlay)).toBeUndefined();
  expect(ui.container.querySelector(".error-projection, [role='alert']")).not.toBeNull();
  expect(ui.container.textContent).toContain("projection unavailable");
});

test("停止结果未知时保留会话停止入口并显示真实错误", async () => {
  const value = control({ value: projection(true, null), stopError: new Error("stop unknown") });
  const ui = await render(value);
  expect(ui.button(stopChangeSessions)).toBeDefined();
  expect(ui.container.textContent).toContain("stop unknown");
  await userEvent.click(ui.button(stopChangeSessions)!);
  expect(value.stopExecution).toHaveBeenCalledOnce();
});

function LiveControls({ projectId }: { projectId: string }) {
  const value = useWorkRoundProjection(projectId, "change", 1, "Running");
  return <><OrchestrationControls projectId={projectId} onOpenChange={() => {}} /><WorkRoundControlContext.Provider value={value}><WorkRoundHeaderControls locale="zh-CN" t={t} /></WorkRoundControlContext.Provider></>;
}

test("Header seeds its control after listening and stays idle without new facts", async () => {
  const projectId = crypto.randomUUID();
  let release!: () => void;
  const installation = new Promise<void>(resolve => { release = resolve; });
  let current = projection(true, null);
  const read = vi.fn(() => current);
  mockIPC(command => command === "get_work_round_control" ? read() : 0);
  const { __TAURI_INTERNALS__: tauri } = window as unknown as {
    __TAURI_INTERNALS__: { invoke: typeof invoke };
  };
  const send = tauri.invoke;
  vi.spyOn(tauri, "invoke").mockImplementation(async (command, args, options) => {
    if (command === "plugin:event|listen" && (args as { event?: string })?.event === "sdable-projection-invalidated") {
      await installation;
    }
    return send(command, args, options);
  });
  container = document.body.appendChild(document.createElement("div"));

  function Header() {
    const value = useWorkRoundProjection(projectId, "change", 1, "Running");
    return <WorkRoundControlContext.Provider value={value}><WorkRoundHeaderControls locale="zh-CN" t={t} /></WorkRoundControlContext.Provider>;
  }
  try {
    await renderReact(<Header />, { container: container! });
    expect(read).not.toHaveBeenCalled();
    current = projection(false, "noProgress", 2);
    release();
    await expect.poll(() => container!.querySelector(`button[aria-label="${t.workRoundPlay}"]`)).not.toBeNull();
    expect(read).toHaveBeenCalledOnce();
    vi.useFakeTimers();
    await vi.advanceTimersByTimeAsync(15_000);
    expect(read).toHaveBeenCalledOnce();
  } finally {
    release();
    vi.useRealTimers();
  }
});

test("托管暂停、阻塞或接管均不阻止 Header 提交 Change play，状态回读真实命令结果", async () => {
  const projectId = crypto.randomUUID();
  let playing = false;
  let reject = false;
  let keepPaused = true;
  let reads = 0;
  let historyReads = 0;
  const calls: { projectId: string; changeId: string; playing: boolean; commandId: string }[] = [];
  mockIPC((command, args) => {
    if (command === "get_orchestration") return { snapshot: { configuration: { projectId, paused: true, pauseReason: "humanPaused", revision: 1, workLimit: 2, blockedLimit: 2, authorization: null }, tasks: [{ id: "task", changeId: "change", group: "blocked", waitingReason: "humanDecision", operation: null, lastOperation: null, handedOver: true, acceptanceWait: null, humanStart: null }], requests: [], markers: [], backpressure: false, humanStartCount: 0 }, failure: null, merged: [] };
    if (command === "get_work_round_control") { reads++; return projection(playing, playing ? null : "humanPaused"); }
    if (command === "get_work_round_projection") { historyReads++; return { round: null, history: [] }; }
    if (command === "set_work_round_playback") {
      calls.push(args as typeof calls[number]);
      if (reject) throw new Error("真实启动失败");
      playing = !keepPaused && Boolean((args as { playing: boolean }).playing);
      return projection(playing, playing ? null : "humanPaused", calls.length + 1);
    }
    return 0;
  });
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<LiveControls projectId={projectId} />, { container: container! });
  const play = () => container!.querySelector<HTMLButtonElement>(`button[aria-label="${t.workRoundPlay}"]`);
  await expect.poll(() => play()?.disabled).toBe(false);
  expect(container.querySelector('button[aria-label="开启或恢复本项目托管"]')).not.toBeNull();
  reject = true;
  await userEvent.click(play()!);
  await expect.poll(() => container!.textContent).toContain("真实启动失败");
  expect(play()).not.toBeNull();
  reject = false;
  await userEvent.click(play()!);
  await expect.poll(() => play()?.disabled).toBe(false);
  expect(container.textContent).not.toContain("真实启动失败");
  expect(calls).toHaveLength(2);
  expect(calls[0]!.commandId).toMatch(/^[0-9a-f-]{36}$/);
  expect(calls[1]).toEqual({ projectId, changeId: "change", playing: true, commandId: expect.any(String) });
  expect(calls[1]!.commandId).not.toBe(calls[0]!.commandId);
  keepPaused = false;
  await userEvent.click(play()!);
  await expect.poll(() => container!.querySelector(`button[aria-label="${t.workRoundPause}"]`)).not.toBeNull();
  expect(calls[2]).toEqual({ projectId, changeId: "change", playing: true, commandId: expect.any(String) });
  expect(calls[2]!.commandId).not.toBe(calls[1]!.commandId);
  await userEvent.click(container!.querySelector<HTMLButtonElement>(`button[aria-label="${t.workRoundPause}"]`)!);
  await expect.poll(() => play()).not.toBeNull();
  expect(calls[3]).toEqual({ projectId, changeId: "change", playing: false, commandId: expect.any(String) });
  expect(calls[3]!.commandId).not.toBe(calls[2]!.commandId);
  expect(reads).toBe(1);
  expect(historyReads).toBe(0);
  expect(container.querySelector('button[aria-label="开启或恢复本项目托管"]')).not.toBeNull();
});


test("red pause invokes only the selected Change composite stop, independently of WorkRound playback", async () => {
  const projectId = crypto.randomUUID();
  const invokeStop = vi.fn();
  const commands: string[] = [];
  mockIPC((command, args) => {
    commands.push(command);
    if (command === "get_work_round_control") return projection(false, "humanStopped");
    if (command === "stop_change_execution") { invokeStop(args); return {}; }
    return 0;
  });
  container = document.body.appendChild(document.createElement("div"));

  function Header() {
    const value = useWorkRoundProjection(projectId, "change", 4, "Running");
    return <WorkRoundControlContext.Provider value={value}><WorkRoundHeaderControls locale="zh-CN" t={t} /></WorkRoundControlContext.Provider>;
  }
  await renderReact(<Header />, { container: container! });
  await expect.poll(() => container!.querySelector(`button[aria-label="${stopChangeSessions}"]`)).not.toBeNull();
  await userEvent.click(container.querySelector<HTMLButtonElement>(`button[aria-label="${stopChangeSessions}"]`)!);
  await expect.poll(() => invokeStop.mock.calls.length).toBe(1);
  expect(invokeStop.mock.calls[0]).toEqual([{ projectId, changeId: "change", expectedRevision: 4, commandId: expect.any(String) }]);
  expect(commands).not.toContain("stop_project_execution");
  expect(commands).not.toContain("set_work_round_playback");
});

test("first Running view shows Pause without Play after the startup control replaces a stale Draft pause", async () => {
  const projectId = crypto.randomUUID();
  let persisted = projection(false, "hostRestart");
  const reads = vi.fn();
  const mutations = vi.fn();
  mockIPC(command => {
    if (command === "get_work_round_control") { reads(persisted); return persisted; }
    if (command === "set_work_round_playback") mutations();
    return 0;
  });
  container = document.body.appendChild(document.createElement("div"));

  const workspace = async (stage: "Draft" | "Running", revision: number) => await renderReact(<ChangeWorkspaceSurface view="chat" workRound={{ projectId, changeId: "change", revision, stage }}
      header={stage === "Running" && <WorkRoundHeaderControls locale="zh-CN" t={t} />}
      stages={null} detail={null} discussion={null} preview={null} />, { container: container! });
  const button = (label: string) => container!.querySelector(`button[aria-label="${label}"]`);
  await workspace("Draft", 1);
  await expect.poll(() => reads.mock.calls.length).toBe(1);
  persisted = projection(true, null, 2);
  await workspace("Running", 2);
  await expect.poll(() => button(t.workRoundPause)).not.toBeNull();
  expect(button(t.workRoundPlay)).toBeNull();
  expect(mutations).not.toHaveBeenCalled();
});

test("A scoped control event updates the Header after leaving the WorkRound track", async () => {
  const projectId = crypto.randomUUID();
  const reads: string[] = [];
  mockIPC(command => {
    if (command === "get_work_round_control") { reads.push(command); return projection(true, null); }
    if (command === "get_work_round_projection") { reads.push(command); return { round: null, history: [] }; }
    if (command === "get_change_projection") reads.push(command);
    return 0;
  });
  container = document.body.appendChild(document.createElement("div"));

  const workspace = async (view: "detail" | "chat") => await renderReact(<ChangeWorkspaceSurface view={view} workRound={{ projectId, changeId: "change", revision: 1, stage: "Running" }}
      header={<WorkRoundHeaderControls locale="zh-CN" t={t} />} stages={null} detail={null}
      discussion={<VisibleWorkRoundProgress />} preview={null} />, { container: container! });
  const play = () => container!.querySelector(`button[aria-label="${t.workRoundPlay}"]`);
  await workspace("detail");
  await expect.poll(() => reads).toEqual(["get_work_round_control"]);
  await workspace("chat");
  await expect.poll(() => reads).toEqual(["get_work_round_control", "get_work_round_projection"]);
  await workspace("detail");
  const releaseDetail = changeDetailReads.retain(createProjectStore(projectId), "change");
  try {
    await emit("sdable-projection-invalidated", {
      revision: getProjectionSignal().revision + 1, projectId, resourceId: "change", domain: "change", coordinatorOnly: true,
      workflowControl: projection(false, "noProgress", 2),
    });
    await expect.poll(play).not.toBeNull();
    expect(reads).toEqual(["get_work_round_control", "get_work_round_projection"]);
  } finally {
    releaseDetail();
  }
});

test("scoped Coordinator summaries show and clear blocker attention without reading Change materials", async () => {
  const projectId = crypto.randomUUID();
  const reads: string[] = [];
  mockIPC(command => {
    if (command === "get_work_round_control" || command === "get_change_projection") reads.push(command);
    return command === "get_work_round_control" ? projection(true, null) : 0;
  });
  function Status() {
    const control = useWorkRoundProjection(projectId, "change", 1, "Running");
    return <span data-attention={String(control.awaitingHuman)} />;
  }
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<Status />, { container: container! });
  await expect.poll(() => reads).toEqual(["get_work_round_control"]);
  const publish = async (awaitingHuman: boolean) => {
    await emit("sdable-projection-invalidated", {
      revision: getProjectionSignal().revision + 1, domain: "change", projectId, resourceId: "change", coordinatorOnly: true,
      workRoundSummary: { summary: { playing: true, working: false, awaitingHuman, round: null, boundSessionIds: [] } },
    });
  };
  await publish(true);
  await expect.poll(() => container!.querySelector("[data-attention]")?.getAttribute("data-attention")).toBe("true");
  await publish(false);
  await expect.poll(() => container!.querySelector("[data-attention]")?.getAttribute("data-attention")).toBe("false");
  expect(reads).toEqual(["get_work_round_control"]);
});

test("late control snapshots for another Project cannot replace the selected Change control", async () => {
  let settleOld!: (value: WorkflowControl) => void;
  const old = new Promise<WorkflowControl>(resolve => { settleOld = resolve; });
  mockIPC((command, args) => {
    if (command === "get_work_round_control") return (args as { projectId: string }).projectId === "A" ? old : projection(false, "noProgress", 2);
    return 0;
  });
  container = document.body.appendChild(document.createElement("div"));

  function Header({ projectId }: { projectId: string }) {
    const value = useWorkRoundProjection(projectId, "change", 1, "Running");
    return <WorkRoundControlContext.Provider value={value}><WorkRoundHeaderControls locale="zh-CN" t={t} /></WorkRoundControlContext.Provider>;
  }
  await renderReact(<Header projectId="A" />, { container: container! });
  const currentHeader = <Header projectId="B" />;
  const view = await renderReact(currentHeader, { container: container! });
  await expect.poll(() => container!.querySelector(`button[aria-label="${t.workRoundPlay}"]`)).not.toBeNull();
  settleOld(projection(true, null, 3));
  await view.rerender(currentHeader);
  expect(container.querySelector(`button[aria-label="${t.workRoundPlay}"]`)).not.toBeNull();
  expect(container.querySelector(`button[aria-label="${t.workRoundPause}"]`)).toBeNull();
});


test("a WorkRound history invalidation arriving during the initial read reconciles the newest snapshot", async () => {
  const projectId = crypto.randomUUID();
  let reads = 0;
  let resolveOld!: (value: { round: null; history: [] }) => void;
  const old = new Promise<{ round: null; history: [] }>(resolve => { resolveOld = resolve; });
  const round = { roundId: "round", ordinal: 0, role: "worker", expectedOutcome: "readyOrBlockerCommand",
    workerSessionId: "worker", reviewSessionId: "reviewer", submissionId: "submission", submissionStatus: null,
    outcome: null, createdAtMs: 1, closedAtMs: null };
  const nextRound = { ...round, roundId: "round-1", ordinal: 1 };
  mockIPC((command, args) => {
    if (command === "get_work_round_control") return projection(true, null);
    if (command === "get_work_round_projection") {
      reads++;
      if (reads === 1) return old;
      if (reads === 3) {
        expect(args).toEqual({ projectId, changeId: "change", roundIds: ["round-1"] });
        return { round: nextRound, history: [nextRound] };
      }
      expect(args).toEqual({ projectId, changeId: "change" });
      if (reads === 4) throw new Error("WorkRound history unavailable");
      if (reads === 5) return { round: nextRound, history: [round, nextRound] };
      return { round, history: [round] };
    }
    return 0;
  });
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<ChangeWorkspaceSurface view="chat"
    workRound={{ projectId, changeId: "change", revision: 1, stage: "Running" }}
    header={<WorkRoundHeaderControls locale="zh-CN" t={t} />} stages={null} detail={null}
    discussion={<VisibleWorkRoundProgress />} preview={null} />, { container: container! });
  await expect.poll(() => reads).toBe(1);
  const publish = async (resourceId: string, offset = 1, history = true, roundId = "round") => {
    await emit("sdable-projection-invalidated", {
      revision: getProjectionSignal().revision + offset, projectId, resourceId, domain: "change", coordinatorOnly: true,
      ...(history ? { workRoundHistory: { roundIds: [roundId] } }
        : { workRoundSummary: { scope: { roundId, sessionId: "worker" }, status: { working: true } } }),
    });
  };
  await publish("change", 1, false);
  await publish("other");
  expect(reads).toBe(1);
  await publish("change");
  resolveOld({ round: null, history: [] });
  await expect.poll(() => container!.textContent).toContain(t.workRoundSubmissionNumber(1));
  expect(reads).toBe(2);
  await publish("change", 1, true, "round-1");
  await expect.poll(() => container!.textContent).toContain(t.workRoundSubmissionNumber(2));
  expect(container.querySelector(".work-round-node")?.getAttribute("aria-label")).toContain(t.workRoundSubmissionNumber(1));
  await publish("change", 0, true, "round-1");
  expect(reads).toBe(3);
  await publish("other", 2);
  await expect.poll(() => container!.textContent).toContain("WorkRound history unavailable");
  expect(container.querySelector(".work-round-node")?.getAttribute("aria-label")).toContain(t.workRoundSubmissionNumber(1));
  const retry = [...container.querySelectorAll("button")].find(button => button.textContent === t.retry);
  expect(retry).toBeDefined();
  await userEvent.click(retry!);
  await expect.poll(() => container!.textContent).not.toContain("WorkRound history unavailable");
  expect(reads).toBe(5);
});
