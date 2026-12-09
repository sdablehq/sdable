import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
import { page, userEvent } from "vitest/browser";
import { OrchestrationControls } from "./OrchestrationControls";
import { POLICY, type Projection } from "./store";
import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC as installIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { Tooltip } from "@base-ui/react/tooltip";
import type { AdoptionListItem } from "./OrchestrationDialog";
import { useState } from "react";
import { ChangeBoard } from "../projects/ChangeBoard";
import { AcceptInteractionProvider } from "../projects/AcceptInteraction";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { locales } from "../../i18n/locales";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { ChangeListQuery } from "../../types/changeQuery";
import type { AdoptionCandidate, QueueObject } from "./store";

function mockIPC(respond: Parameters<typeof installIPC>[0], queue: QueueObject[] = []) {
  installIPC(async (command, args) => command === "get_orchestration_queue" ? structuredClone(queue) : respond(command, args), { shouldMockEvents: true });
}
vi.mock("../projects/useChangeQueryStream", () => ({
  useChangeQueryStream: (projectId: string, { stage = "Draft" }: ChangeListQuery) => ({
    page: {
      items: [{ change: { ...changeFixture({ projectId, id: stage.toLowerCase(), stage, revision: 4 }), hasDescription: true } }],
      matchedCount: 1,
      totalCount: 1,
    },
  }),
}));

let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();  clearMocks();  });
async function mount(node: React.ReactNode) { container = document.createElement("div"); document.body.append(container);  await renderReact(<Tooltip.Provider>{node}</Tooltip.Provider>, { container: container! }); }
function projection(projectId: string): Projection {
  return { snapshot: { configuration: { projectId, revision: 0, workLimit: 2, blockedLimit: 2, authorization: null }, tasks: [], requests: [], backpressure: false, humanStartCount: 0 }, paused: true, failure: null, titles: {} };
}
function enabled(projectId: string): Projection {
  const value = projection(projectId);
  value.paused = false;
  value.snapshot.configuration.authorization = { policy: POLICY };
  return value;
}
function task(changeId: string, group: "work" | "blocked" = "work", handedOver = false) {
  return { id: `task-${changeId}`, changeId, group, waitingReason: null, operation: null, lastOperation: null, handedOver, settledReason: null, temporary: false, acceptanceWait: null, humanStart: null };
}
function change(id: string, stage: AdoptionListItem["stage"], revision: number): AdoptionListItem {
  return { id, title: `${id} 标题`, stage, revision };
}
function dropEvents(): { over: DragEvent; drop: DragEvent } {
  return {
    over: new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer: new DataTransfer() }),
    drop: new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: new DataTransfer() }),
  };
}
async function openManagement() {
  await expect.poll(() => container!.querySelector<HTMLButtonElement>('button[aria-label="编辑托管模式"]')).not.toBeNull();
  container!.querySelector<HTMLButtonElement>('button[aria-label="编辑托管模式"]')!.click();
  await expect.poll(() => document.querySelector("dialog")?.open).toBe(true);
}
function dialogButton(label: string) {
  return [...document.querySelectorAll<HTMLButtonElement>("dialog button")].find(button => button.textContent === label)!;
}

test("整卡托付回读真实任务，Running 与 Ready 只给在队列里的任务显示角标", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  value.snapshot.tasks = [task("ready", "blocked")];
  const calls: Array<{ operation: string; changeId: string }> = [];
  let resumeAdoption!: () => void;
  const adoption = new Promise<void>(resolve => { resumeAdoption = resolve; });
  let summaryReads = 0;
  mockIPC(async (command, args) => {
    if (command === "get_orchestration") {
      summaryReads++;
      return structuredClone(value);
    }
    if (command === "get_managed_card_markers") return { prepared: [], merged: [] };
    if (command === "control_orchestration") {
      calls.push(args as typeof calls[number]);
      await adoption;
      value.snapshot.tasks.push(task("running"));
    }
    return 0;
  });

  const workspace = createWorkspaceStore();
  const t = locales["zh-CN"];
  const onOpenChange = vi.fn();
  const noop = () => {};
  function BoardAndControls() {
    const [candidate, setCandidate] = useState<AdoptionCandidate | null>(null);
    return <WorkspaceStoreContext.Provider value={workspace}>
      <AcceptInteractionProvider t={t} desktop={false} projectId={projectId} operations={{}} executionFor={() => null}
        begin={() => true} finish={noop} dispatch={async () => {}}>
        <ChangeBoard view="current" projectId={projectId} range={{ start: "", end: "" }}
          refreshRevision={0} selectedChangeId={null} onSelectChange={noop} pendingChangeOperations={{}}
          isDraftRunnable={() => false} onAdvanceDraft={noop} onWorkRoundPlayback={async () => {}}
          onPrepareAccept={noop} onOpenChange={onOpenChange} changeStageLabel={stage => stage}
          onAdoptionDrag={setCandidate} t={t} />
        <OrchestrationControls projectId={projectId} adoptionDrag={candidate} onAdoptionSettled={() => setCandidate(null)} onOpenChange={noop} />
      </AcceptInteractionProvider>
    </WorkspaceStoreContext.Provider>;
  }
  await mount(<BoardAndControls />);
  const card = (id: string) => container!.querySelector<HTMLElement>(`[data-session-drop-change-id="${id}"]`)!;
  const badge = (id: string) => card(id)?.querySelector<HTMLElement>(".managed-corner-badge");
  await expect.poll(() => badge("ready")?.textContent).toBe("托管");
  expect(summaryReads).toBe(1);
  expect(value.snapshot.configuration.authorization).toBeNull();
  expect(badge("ready")!.hasAttribute("draggable")).toBe(false);
  expect(badge("running")).toBeNull();
  expect(card("running").draggable).toBe(true);
  expect(card("ready").draggable).toBe(true);
  expect(card("draft").draggable).toBe(false);
  expect(card("done").draggable).toBe(false);

  const zone = container!.querySelector(".orchestration-control")!;
  const transfer = new DataTransfer();
  const drag = (target: Element, type: string) => target.dispatchEvent(
    new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: transfer }),
  );
  drag(card("ready"), "dragstart");
  await expect.poll(() => {
    drag(zone, "dragover");
    return zone.getAttribute("data-adoption");
  }).toBe("forbidden");
  expect(zone.querySelector('[role="status"]')?.textContent).toContain("已有活动托管任务");
  drag(zone, "drop");
  drag(card("ready"), "dragend");
  expect(calls).toHaveLength(0);

  await userEvent.dragAndDrop(card("running").querySelector(".board-card__title")!, zone);
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]).toMatchObject({ operation: "adopt", changeId: "running" });
  expect(badge("running")).toBeNull();
  expect(onOpenChange).not.toHaveBeenCalled();

  resumeAdoption();
  await expect.poll(() => badge("running")?.textContent).toBe("托管");
  await expect.poll(() => zone.textContent).toContain("工作 1/2");
  expect(zone.getAttribute("data-running")).toBe("false");
  value.snapshot.tasks[0]!.handedOver = true;
  await emit("sdable-orchestration-updated", projectId);
  await expect.poll(() => badge("ready")).toBeNull();
  expect(badge("running")?.textContent).toBe("托管");

  value.snapshot.tasks[1]!.group = "settled";
  await emit("sdable-orchestration-updated", projectId);
  await expect.poll(() => badge("running")).toBeNull();
  card("running").querySelector<HTMLButtonElement>(".board-card")!.click();
  expect(onOpenChange).toHaveBeenCalledWith(expect.objectContaining({ id: "running" }));
});

test("已接管未结算订阅不占名额也不阻止再次托付", async () => {
  const projectId = crypto.randomUUID();
  const value = enabled(projectId);
  value.snapshot.tasks = [task("old", "work", true)];
  const calls: Array<{ operation: string; changeId?: string }> = [];
  mockIPC((command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "control_orchestration") {
      calls.push(args as { operation: string; changeId?: string });
      value.snapshot.tasks.push(task("reappearing"));
      return null;
    }
    return 0;
  });
  await mount(<OrchestrationControls projectId={projectId} adoptionDrag={{ projectId, changeId: "reappearing", revision: 2, stage: "Running" }} onOpenChange={() => {}} />);
  await expect.poll(() => container!.textContent).toContain("工作 0/2");
  const zone = container!.querySelector(".orchestration-control")!;
  zone.dispatchEvent(new DragEvent("dragenter", { bubbles: true, cancelable: true, dataTransfer: new DataTransfer() }));
  zone.dispatchEvent(dropEvents().over);
  await expect.poll(() => zone.getAttribute("data-adoption")).toBe("allowed");
  expect(zone.querySelector(".orchestration-control__adoption")).toBeNull();
  zone.dispatchEvent(dropEvents().drop);
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]).toMatchObject({ operation: "adopt", changeId: "reappearing" });
});

test("管理弹窗把已接管订阅排除在现有任务和名额之外", async () => {
  const projectId = crypto.randomUUID();
  const value = enabled(projectId);
  value.snapshot.tasks = [task("reappearing", "work", true)];
  const ready = change("reappearing", "Ready", 6);
  const calls: Array<{ operation: string; changeId?: string }> = [];
  mockIPC((command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "list_orchestration_adoption_candidates") return [ready];
    if (command === "control_orchestration") {
      calls.push(args as { operation: string; changeId?: string });
      value.snapshot.tasks.push(task("reappearing"));
      return null;
    }
    return 0;
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  dialogButton("纳入托管").click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("reappearing 标题");
  expect(document.querySelector("dialog")!.textContent).toContain("暂无托管任务");
  expect(page.getByRole("button", { name: /刷新/ }).elements()).toHaveLength(0);
  expect(document.querySelector<HTMLButtonElement>('[data-adoption-change="reappearing"]')!.disabled).toBe(false);
  document.querySelector<HTMLButtonElement>('[data-adoption-change="reappearing"]')!.click();
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]).toMatchObject({ operation: "adopt", changeId: "reappearing" });
});

test("禁止状态使用非颜色信号和可读原因且放下不提交", async () => {
  const cases: Array<[string, (value: Projection) => void, string]> = [
    ["满额", value => { value.snapshot.tasks.push(task("a"), task("b")); }, "工作名额已满"],
    ["背压", value => { value.snapshot.backpressure = true; }, "托管背压"],
    ["已有任务", value => { value.snapshot.tasks.push(task("running")); }, "已有活动托管任务"],
  ];
  for (const [name, arrange, reason] of cases) {
    const projectId = crypto.randomUUID();
    const value = enabled(projectId);
    arrange(value);
    let calls = 0;
    let settled = 0;
    mockIPC(command => {
      if (command === "get_orchestration") return structuredClone(value);
      if (command === "get_projection_invalidation_revision") return 0;
      if (command === "control_orchestration") calls++;
      return 0;
    });
    await mount(<OrchestrationControls projectId={projectId} adoptionDrag={{ projectId, changeId: "running", revision: 2, stage: "Ready" }} onAdoptionSettled={() => settled++} onOpenChange={() => {}} />);
    await expect.poll(() => container!.querySelector(".orchestration-control__counts")).not.toBeNull();
    const zone = container!.querySelector(".orchestration-control")!;
    zone.dispatchEvent(new DragEvent("dragenter", { bubbles: true, cancelable: true, dataTransfer: new DataTransfer() }));
    zone.dispatchEvent(dropEvents().over);
    await expect.poll(() => zone.getAttribute("data-adoption")).toBe("forbidden");
    expect(zone.textContent, name).toContain(`⊘ 禁止放入 · ${reason}`);
    expect(zone.textContent, name).not.toContain("↓ 可放入托管");
    zone.dispatchEvent(dropEvents().drop);
    await expect.poll(() => settled).toBe(1);
    expect(calls, name).toBe(0);
    await cleanupReact();  container = undefined;
  }
});

test("暂停时管理弹窗提供键盘可用的纳入托管入口并在成功后返回焦点", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const calls: Array<{ operation: string; changeId?: string }> = [];
  const running = change("运行中变更", "Running", 9);
  let candidateReads = 0;
  const ready = change("就绪变更", "Ready", 3);
  mockIPC((command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "list_orchestration_adoption_candidates") {
      candidateReads++;
      return value.snapshot.tasks.length ? [ready] : [running, ready];
    }
    if (command === "query_changes") throw new Error("Board query is not a candidate read");
    if (command === "control_orchestration") {
      calls.push(args as { operation: string; changeId?: string });
      value.snapshot.tasks.push(task("运行中变更"));
      return null;
    }
    return 0;
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("暂无托管任务");
  expect(candidateReads).toBe(0);
  expect(document.querySelector("dialog")!.textContent).not.toContain(running.title);
  const trigger = dialogButton("纳入托管");
  trigger.focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain(running.title);
  expect(candidateReads).toBe(1);
  trigger.click();
  await expect.poll(() => trigger.getAttribute("aria-expanded")).toBe("false");
  expect(document.querySelector("dialog")!.textContent).not.toContain(running.title);
  ready.title = "更新后的就绪变更";
  trigger.click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain(ready.title);
  const row = [...document.querySelectorAll<HTMLElement>(".orchestration-adoption__item")].find(item => item.textContent?.includes("运行中变更"))!;
  row.querySelector<HTMLButtonElement>("button")!.click();
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]).toMatchObject({ operation: "adopt", changeId: "运行中变更" });
  await expect.poll(() => document.activeElement).toBe(trigger);
  await expect.poll(() => document.querySelector("dialog")!.textContent).not.toContain("运行中变更");
  expect(document.querySelector("dialog")!.textContent).toContain("就绪变更");
  expect(candidateReads).toBe(2);
});

test("托付失败保留可重试行、显示原诊断并把焦点返回原按钮", async () => {
  const projectId = crypto.randomUUID();
  const value = enabled(projectId);
  let fail = true;
  let calls = 0;
  const ready = change("重试变更", "Ready", 5);
  mockIPC(command => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "list_orchestration_adoption_candidates") return [ready];
    if (command === "control_orchestration") {
      calls++;
      if (fail) throw new Error("真实托付失败");
      value.snapshot.tasks.push(task("重试变更"));
      return null;
    }
    return 0;
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  dialogButton("纳入托管").click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("重试变更");
  const button = () => document.querySelector<HTMLButtonElement>('[data-adoption-change="重试变更"]')!;
  button().click();
  await expect.poll(() => calls).toBe(1);
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("真实托付失败");
  expect(document.querySelector("dialog")!.textContent).toContain("重试变更");
  await expect.poll(() => document.activeElement?.getAttribute("data-adoption-change")).toBe("重试变更");
  fail = false;
  button().click();
  await expect.poll(() => calls).toBe(2);
  await expect.poll(() => document.querySelector("dialog")!.textContent).not.toContain("重试变更");
});

test("可托付列表区分读取失败与空列表并可重试", async () => {
  const projectId = crypto.randomUUID();
  const value = enabled(projectId);
  let fail = true;
  const ready = change("恢复后的变更", "Ready", 2);
  mockIPC(command => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "list_orchestration_adoption_candidates") {
      if (fail) throw new Error("真实读取失败");
      return [ready];
    }
    return 0;
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  dialogButton("纳入托管").click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("可托付 Change 读取失败");
  expect(document.querySelector("dialog")!.textContent).not.toContain("没有可托付的 Change");
  fail = false;
  dialogButton("重试读取").click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("恢复后的变更");
});

test("没有可托付 Change 时显示空态而不是读取失败", async () => {
  const projectId = crypto.randomUUID();
  const value = enabled(projectId);
  mockIPC(command => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "list_orchestration_adoption_candidates") return [];
    return 0;
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  dialogButton("纳入托管").click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("没有可托付的 Change");
  expect(document.querySelector("dialog")!.textContent).not.toContain("可托付 Change 读取失败");
});

test("项目队列按四区展示，键盘与拖放使用同一移动回执", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue: QueueObject[] = [
    { kind: "initiative", id: "initiative:queue", title: "等待中的专项", zone: "waiting", waitingPosition: 1, manuallyRemoved: false, advancing: false, members: [] },
    { kind: "change", id: "change:queue", title: "等待中的 Change", zone: "waiting", waitingPosition: 2, manuallyRemoved: false, advancing: false, members: [] },
    { kind: "change", id: "pending-change", title: "结算中的 Change", zone: "waiting", waitingPosition: 3, manuallyRemoved: false, advancing: true, members: [] },
    { kind: "change", id: "outside-change", title: "托管外 Change", zone: "outside", waitingPosition: null, manuallyRemoved: false, advancing: false, members: [] },
    { kind: "change", id: "outside-second", title: "另一个托管外 Change", zone: "outside", waitingPosition: null, manuallyRemoved: false, advancing: false, members: [] },
    { kind: "change", id: "working-change", title: "工作中的 Change", zone: "work", waitingPosition: null, manuallyRemoved: false, advancing: false, members: [] },
  ];
  const calls: Array<{ command: string; args: Record<string, unknown> }> = [];
  mockIPC(async (command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_managed_card_markers") return { prepared: [], merged: [] };
    if (command === "move_orchestration_queue_object" || command === "advance_orchestration_object") {
      calls.push({ command, args: args as Record<string, unknown> });
      const id = (args as { id: string }).id;
      const item = queue.find(object => object.id === id)!;
      const target = (args as { target?: QueueObject["zone"] }).target;
      if (command === "advance_orchestration_object") { item.zone = "work"; item.waitingPosition = null; }
      else if (target) { item.zone = target; item.waitingPosition = target === "waiting" ? 9 : null; }
      if (command === "move_orchestration_queue_object" && id === "change:queue") {
        return { queue: structuredClone(queue), admitted: false, anchorMissing: true };
      }
      return { queue: structuredClone(queue), admitted: true, anchorMissing: false };
    }
    if (command === "rebuild_orchestration_queue") { calls.push({ command, args: args as Record<string, unknown> }); return null; }
    return 0;
  }, queue);
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("等待中的专项");
  for (const zone of ["工作", "阻塞", "等待", "托管外"]) expect(document.querySelector("dialog")!.textContent).toContain(zone);
  expect(document.querySelector("dialog")!.textContent).toContain("第 1 位");
  expect(document.querySelector("dialog")!.textContent).toContain("第 3 位");

  const row = (title: string) => [...document.querySelectorAll<HTMLElement>(".orchestration-queue__item")]
    .find(item => item.querySelector("strong")?.textContent === title)!;
  const button = (id: string, label: string) => [...row(id).querySelectorAll<HTMLButtonElement>("button")]
    .find(entry => entry.textContent === label)!;

  const pending = row("结算中的 Change");
  expect(pending.draggable).toBe(false);
  expect(button("结算中的 Change", "现在推进").disabled).toBe(true);

  await expect.poll(() => button("等待中的专项", "后移").disabled).toBe(false);
  button("等待中的专项", "后移").click();
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]).toMatchObject({ command: "move_orchestration_queue_object", args: { kind: "initiative", id: "initiative:queue", target: "waiting", anchor: { kind: "change", id: "pending-change" } } });

  await expect.poll(() => button("等待中的专项", "移出托管").disabled).toBe(false);
  button("等待中的专项", "移出托管").click();
  await expect.poll(() => calls.length).toBe(2);
  expect(calls[1]).toMatchObject({ command: "move_orchestration_queue_object", args: { kind: "initiative", id: "initiative:queue", target: "outside", anchor: null } });

  await expect.poll(() => button("另一个托管外 Change", "现在推进").disabled).toBe(false);
  button("另一个托管外 Change", "现在推进").click();
  await expect.poll(() => calls.length).toBe(3);
  expect(calls[2]).toMatchObject({ command: "advance_orchestration_object", args: { kind: "change", id: "outside-second" } });

  await expect.poll(() => row("托管外 Change").draggable).toBe(true);
  const drag = (type: string, target: Element) => target.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: new DataTransfer() }));
  drag("dragstart", row("工作中的 Change"));
  drag("drop", document.querySelector('[data-queue-zone="waiting"]')!);
  await expect.poll(() => calls.length).toBe(3);
  drag("dragend", row("工作中的 Change"));

  drag("dragstart", row("托管外 Change"));
  drag("dragover", document.querySelector('[data-queue-zone="work"]')!);
  drag("drop", document.querySelector('[data-queue-zone="work"]')!);
  await expect.poll(() => calls.length).toBe(4);
  expect(calls[3]!.command).toBe("move_orchestration_queue_object");
  expect(calls[3]!.args).toMatchObject({ id: "outside-change", target: "work" });

  await expect.poll(() => button("等待中的 Change", "后移").disabled).toBe(false);
  button("等待中的 Change", "后移").click();
  await expect.poll(() => calls.length).toBe(5);
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("落点已离开等待顺序");

  await expect.poll(() => dialogButton("重新观察等待顺序").disabled).toBe(false);
  dialogButton("重新观察等待顺序").click();
  await expect.poll(() => calls.some(call => call.command === "rebuild_orchestration_queue")).toBe(true);
  expect(calls.filter(call => call.args.commandId != null).length).toBe(5);
});
