import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
import { page, userEvent } from "vitest/browser";
import { emit } from "@tauri-apps/api/event";
import { OrchestrationControls } from "./OrchestrationControls";
import { POLICY, type Projection, type QueueObject } from "./store";
import { afterEach, expect, test } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC as installIPC } from "@tauri-apps/api/mocks";
import { Tooltip } from "@base-ui/react/tooltip";

function mockIPC(respond: Parameters<typeof installIPC>[0], queue: QueueObject[] = []) {
  installIPC(async (command, args) => command === "get_orchestration_queue" ? structuredClone(queue) : respond(command, args), { shouldMockEvents: true });
}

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
function queueObject(id: string, zone: QueueObject["zone"], overrides: Partial<QueueObject> = {}): QueueObject {
  const stage = zone === "work" ? "Running" : zone === "blocked" ? "Running" : "Draft";
  return {
    kind: "change", id, title: `${id} 标题`, zone, waitingPosition: zone === "waiting" ? 1 : null,
    manuallyRemoved: false, advancing: false,
    members: [{ changeId: id, stage, group: zone === "work" ? "work" : zone === "blocked" ? "blocked" : null }],
    ...overrides,
  };
}
function dropEvents(): { over: DragEvent; drop: DragEvent } {
  return {
    over: new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer: new DataTransfer() }),
    drop: new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: new DataTransfer() }),
  };
}
async function openManagement() {
  await expect.poll(() => container!.querySelector<HTMLButtonElement>('button[aria-label="打开托管画板"]')).not.toBeNull();
  container!.querySelector<HTMLButtonElement>('button[aria-label="打开托管画板"]')!.click();
  await expect.poll(() => document.querySelector("dialog")?.open).toBe(true);
}
function row(title: string) {
  return [...document.querySelectorAll<HTMLElement>(".orchestration-queue__item")]
    .find(item => item.querySelector(".orchestration-queue__title")?.textContent?.startsWith(title))!;
}
function rowButton(title: string, label: string) {
  return [...row(title).querySelectorAll<HTMLButtonElement>("button")]
    .find(button => button.textContent === label)!;
}
function optionalRowButton(title: string, label: string) {
  return [...row(title).querySelectorAll<HTMLButtonElement>("button")]
    .find(button => button.textContent === label);
}
function drag(type: string, target: Element, transfer: DataTransfer, clientY?: number) {
  target.dispatchEvent(new DragEvent(type, { bubbles: true, cancelable: true, dataTransfer: transfer, clientY: clientY ?? 0 }));
}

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

test("画板按四区展示等待序号、托管外置顶与专项展开", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  value.snapshot.tasks = [task("work-a"), { ...task("blocked-a", "blocked"), waitingReason: "humanDecision" }];
  value.titles = {
    "work-a": { title: "工作 A", error: null, stage: "Running", canRetryAcceptance: false, humanStartPaused: false },
    "blocked-a": { title: "阻塞 A", error: null, stage: "Running", canRetryAcceptance: false, humanStartPaused: false },
  };
  const initiative = queueObject("initiative:plan", "waiting", {
    kind: "initiative", title: "专项计划", waitingPosition: 1,
    members: [{ changeId: "m1", title: "成员一", stage: "Draft", group: null }, { changeId: "m2", title: "成员二", stage: "Running", group: "work" }],
  });
  const queue: QueueObject[] = [
    initiative,
    queueObject("waiting-a", "waiting", { waitingPosition: 2 }),
    queueObject("outside-manual", "outside", { manuallyRemoved: true }),
    queueObject("outside-normal", "outside"),
    queueObject("work-a", "work", { title: "工作 A" }),
    queueObject("blocked-a", "blocked", { title: "阻塞 A" }),
  ];
  mockIPC(command => command === "get_orchestration" ? structuredClone(value) : 0, queue);
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await expect.poll(() => container!.querySelector(".orchestration-control__counts")?.textContent).toBe("工作 1/2阻塞 1/2");
  expect(container!.querySelector(".orchestration-control")?.getAttribute("data-running")).toBe("false");
  expect(container!.querySelector(".orchestration-control__waves")).toBeNull();
  expect(container!.querySelector('button[aria-label="开启或恢复本项目托管"]')).not.toBeNull();
  await openManagement();
  await expect.poll(() => document.querySelectorAll("[data-queue-zone]").length).toBe(4);
  for (const zone of ["工作", "阻塞", "等待", "托管外"]) expect(document.querySelector("dialog")!.textContent).toContain(zone);

  const waitingRows = [...document.querySelectorAll<HTMLElement>('[data-queue-zone="waiting"] .orchestration-queue__item')];
  expect(waitingRows.map(item => item.querySelector(".orchestration-queue__position")?.textContent)).toEqual(["01", "02"]);
  const outsideRows = [...document.querySelectorAll<HTMLElement>('[data-queue-zone="outside"] .orchestration-queue__item')];
  expect(outsideRows.map(item => item.getAttribute("data-manually-removed"))).toEqual(["true", null]);
  expect(outsideRows[0]!.textContent).toContain("outside-manual");

  const statusIcon = (title: string) => row(title).querySelector<HTMLElement>(".orchestration-queue__status-icon")!;
  expect(statusIcon("工作 A").tabIndex).toBe(0);
  expect(statusIcon("工作 A").getAttribute("aria-label")).toContain("状态：");
  const describedBy = statusIcon("工作 A").getAttribute("aria-describedby")!;
  expect(document.getElementById(describedBy)!.textContent).toContain("工作");
  expect(row("阻塞 A").querySelector(".orchestration-queue__status")!.textContent).toContain("等待人工决定");

  expect(document.querySelector(".orchestration-queue__member")).toBeNull();
  const initiativeRow = row("专项计划");
  expect(initiativeRow.querySelector(".orchestration-queue__type-icon")).not.toBeNull();
  expect(initiativeRow.querySelector(".orchestration-queue__status-icon")).toBeNull();
  expect(initiativeRow.textContent).not.toContain("状态未知");
  expect(initiativeRow.querySelector(".orchestration-queue__member-count")!.textContent).toBe("2");
  row("专项计划").querySelector<HTMLButtonElement>(".orchestration-queue__title")!.click();
  await expect.poll(() => document.querySelectorAll(".orchestration-queue__member").length).toBe(2);
  const members = [...document.querySelectorAll<HTMLElement>(".orchestration-queue__member")];
  expect(members.map(member => member.querySelector(".orchestration-queue__member-title")!.textContent)).toEqual(["成员一", "成员二"]);
  expect(members.map(member => member.querySelector(".orchestration-queue__member-status")!.textContent)).toEqual(["草稿", "运行中 · 工作"]);
  expect(members.every(member => member.querySelector(".orchestration-queue__handle") == null)).toBe(true);
});

test("拖放与键盘使用同一命令，等待首位插入显示预览且只允许合法目标", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue: QueueObject[] = [
    queueObject("waiting-a", "waiting", { waitingPosition: 1 }),
    queueObject("waiting-b", "waiting", { waitingPosition: 2 }),
    queueObject("outside-c", "outside"),
    queueObject("outside-d", "outside"),
  ];
  const calls: Array<{ command: string; args: Record<string, unknown> }> = [];
  installIPC(async (command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_orchestration_queue") return structuredClone(queue);
    if (command === "move_orchestration_queue_object" || command === "advance_orchestration_object") {
      calls.push({ command, args: args as Record<string, unknown> });
      const request = args as { id: string; target?: QueueObject["zone"]; anchor: { id: string } | null };
      const item = queue.find(object => object.id === request.id)!;
      if (command === "advance_orchestration_object") { item.zone = "work"; item.waitingPosition = null; }
      else if (request.target) {
        item.zone = request.target;
        item.waitingPosition = request.target === "waiting" ? 9 : null;
      }
      return { queue: structuredClone(queue), admitted: true, anchorMissing: false };
    }
    return 0;
  }, { shouldMockEvents: true });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("outside-c") != null).toBe(true);

  const heights = [...document.querySelectorAll<HTMLElement>('[data-queue-zone="waiting"] .orchestration-queue__item')].map(item => item.getBoundingClientRect().height);
  const transfer = new DataTransfer();
  drag("dragstart", row("outside-c"), transfer);
  const waitingZone = document.querySelector<HTMLElement>('[data-queue-zone="waiting"]')!;
  const firstWaiting = document.querySelector<HTMLElement>('[data-queue-zone="waiting"] .orchestration-queue__item')!;
  drag("dragover", waitingZone, transfer, firstWaiting.getBoundingClientRect().top + 1);
  await expect.poll(() => waitingZone.querySelector(".orchestration-queue__placeholder") != null).toBe(true);
  expect(waitingZone.querySelector(".orchestration-queue__placeholder")!.textContent).toBe("放到这里");
  expect([...document.querySelectorAll<HTMLElement>('[data-queue-zone="waiting"] .orchestration-queue__item')].map(item => item.getBoundingClientRect().height)).toEqual(heights);
  drag("drop", waitingZone, transfer);
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]).toMatchObject({ command: "move_orchestration_queue_object", args: { id: "outside-c", target: "waiting", anchor: { kind: "change", id: "waiting-a" } } });

  const blockedZone = document.querySelector<HTMLElement>('[data-queue-zone="blocked"]')!;
  const transfer2 = new DataTransfer();
  drag("dragstart", row("outside-d"), transfer2);
  drag("dragover", blockedZone, transfer2);
  expect(blockedZone.querySelector(".orchestration-queue__placeholder")).toBeNull();
  expect(blockedZone.getAttribute("data-drop")).toBeNull();
  drag("drop", blockedZone, transfer2);
  await expect.poll(() => calls.length).toBe(1);

  await expect.poll(() => rowButton("outside-d", "插到等待首位").disabled).toBe(false);
  rowButton("outside-d", "插到等待首位").click();
  await expect.poll(() => calls.length).toBe(2);
  expect(calls[1]).toMatchObject({ command: "move_orchestration_queue_object", args: { id: "outside-d", target: "waiting", anchor: { kind: "change", id: "waiting-a" } } });

  await expect.poll(() => rowButton("waiting-b", "后移").disabled).toBe(false);
  rowButton("waiting-b", "后移").click();
  await expect.poll(() => calls.length).toBe(3);
  expect(calls[2]).toMatchObject({ command: "move_orchestration_queue_object", args: { id: "waiting-b", target: "waiting" } });

  await expect.poll(() => rowButton("waiting-b", "移出托管").disabled).toBe(false);
  rowButton("waiting-b", "移出托管").click();
  await expect.poll(() => calls.length).toBe(4);
  expect(calls[3]).toMatchObject({ command: "move_orchestration_queue_object", args: { id: "waiting-b", target: "outside", anchor: null } });

  row("waiting-a").click();
  expect(calls.length).toBe(4);
});

test("推进中在工作区显示加载行并隐藏把手，临时占用独立显示", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  value.snapshot.configuration.workLimit = 2;
  value.snapshot.humanStartCount = 1;
  value.snapshot.tasks = ["work-a", "work-b"].map(id => task(id));
  const queue: QueueObject[] = [
    queueObject("advancing", "waiting", { advancing: true, title: "推进中的 Change" }),
    queueObject("work-a", "work"),
    queueObject("work-b", "work"),
  ];
  mockIPC(command => command === "get_orchestration" ? structuredClone(value) : 0, queue);
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("推进中的 Change") != null).toBe(true);
  const loadingRow = row("推进中的 Change");
  expect(loadingRow.closest("[data-queue-zone]")!.getAttribute("data-queue-zone")).toBe("work");
  expect(loadingRow.querySelector<HTMLElement>(".orchestration-queue__handle")!.hasAttribute("data-hidden")).toBe(true);
  expect(loadingRow.draggable).toBe(false);
  expect(loadingRow.querySelector(".orchestration-queue__status")!.textContent).toContain("推进中");
  expect([...loadingRow.querySelectorAll<HTMLButtonElement>(".orchestration-queue__actions button")].every(button => button.disabled)).toBe(true);
  expect(document.querySelector('[data-queue-zone="waiting"] .orchestration-queue__item')).toBeNull();
  const temporary = document.querySelector<HTMLElement>(".orchestration-queue__temporary")!;
  expect(temporary.textContent).toBe("+1");
  expect(temporary.getAttribute("aria-label")).toContain("临时占用");
});

test("推进失败显示实际归属与诊断，回读失败保留待确认状态", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue = [queueObject("outside", "outside")];
  let failAdvance = true;
  let failReadback = false;
  installIPC(async (command) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_orchestration_queue") {
      if (failReadback) throw new Error("回读失败");
      return structuredClone(queue);
    }
    if (command === "advance_orchestration_object") {
      if (failAdvance) throw new Error("真实推进失败");
      queue[0]!.zone = "work";
      return { queue: structuredClone(queue), admitted: true, anchorMissing: false };
    }
    return 0;
  }, { shouldMockEvents: true });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("outside") != null).toBe(true);
  rowButton("outside", "现在推进").click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("真实推进失败");
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("结果待确认");
  await expect.poll(() => row("outside") != null).toBe(true);
  expect(row("outside").draggable).toBe(true);

  failReadback = true;
  rowButton("outside", "现在推进").click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("无法回读实际归属");
  const synthetic = () => document.querySelector<HTMLElement>(".orchestration-queue__item[data-synthetic]");
  await expect.poll(() => synthetic()?.textContent).toContain("推进请求失败");
  expect(synthetic()!.textContent).not.toContain("推进中");
  expect(synthetic()!.hasAttribute("aria-busy")).toBe(false);
  expect(document.querySelector('[data-queue-zone="outside"] .orchestration-queue__item')).toBeNull();

  failReadback = false;
  [...document.querySelectorAll<HTMLButtonElement>("dialog button")].find(button => button.textContent === "重试读取")!.click();
  await expect.poll(() => synthetic()).toBeNull();
  await expect.poll(() => row("outside").closest("[data-queue-zone]")!.getAttribute("data-queue-zone")).toBe("outside");
  expect(row("outside").draggable).toBe(true);
  expect(row("outside").querySelector(".orchestration-queue__handle")!.hasAttribute("data-hidden")).toBe(false);
});

test("多个未知推进各自保留诊断，成功读取后一起恢复", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue = [
    queueObject("outside-a", "outside", { members: [{ changeId: "outside-a", stage: "Running", group: null }] }),
    queueObject("outside-b", "outside", { members: [{ changeId: "outside-b", stage: "Running", group: null }] }),
  ];
  let failReadback = false;
  installIPC(async (command) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_orchestration_queue") {
      if (failReadback) throw new Error("回读失败");
      return structuredClone(queue);
    }
    if (command === "advance_orchestration_object") throw new Error("真实推进失败");
    return 0;
  }, { shouldMockEvents: true });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("outside-a") != null).toBe(true);
  failReadback = true;

  await expect.poll(() => rowButton("outside-a", "现在推进").disabled).toBe(false);
  rowButton("outside-a", "现在推进").click();
  await expect.poll(() => document.querySelectorAll(".orchestration-queue__item[data-synthetic]").length).toBe(1);
  await expect.poll(() => row("outside-b") != null).toBe(true);

  await expect.poll(() => rowButton("outside-b", "现在推进").disabled).toBe(false);
  rowButton("outside-b", "现在推进").click();
  await expect.poll(() => document.querySelectorAll(".orchestration-queue__item[data-synthetic]").length).toBe(2);
  await expect.poll(() => [...document.querySelectorAll<HTMLElement>(".orchestration-queue__item[data-synthetic]")]
    .every(item => item.textContent?.includes("推进请求失败"))).toBe(true);
  expect(document.querySelectorAll('[data-queue-zone="outside"] .orchestration-queue__item').length).toBe(0);
  expect(document.querySelectorAll(".error-projection--compact").length).toBeGreaterThanOrEqual(2);

  failReadback = false;
  [...document.querySelectorAll<HTMLButtonElement>("dialog button")].find(button => button.textContent === "重试读取")!.click();
  await expect.poll(() => document.querySelectorAll(".orchestration-queue__item[data-synthetic]").length).toBe(0);
  await expect.poll(() => row("outside-a").closest("[data-queue-zone]")!.getAttribute("data-queue-zone")).toBe("outside");
  await expect.poll(() => row("outside-b").closest("[data-queue-zone]")!.getAttribute("data-queue-zone")).toBe("outside");
  expect(row("outside-a").draggable).toBe(true);
  expect(row("outside-b").draggable).toBe(true);
  expect(document.querySelectorAll(".error-projection--compact").length).toBeGreaterThanOrEqual(2);
  expect(document.querySelector("dialog")!.textContent).not.toContain("无法回读实际归属");
  expect(document.querySelector("dialog")!.textContent).toContain("已回读实际归属");
});

test("移动失败且回读失败后，成功重读把待确认提示改为已确认", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue = [
    queueObject("waiting-a", "waiting", { waitingPosition: 1 }),
    queueObject("waiting-b", "waiting", { waitingPosition: 2 }),
  ];
  let failReadback = false;
  installIPC(async (command) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_orchestration_queue") {
      if (failReadback) throw new Error("回读失败");
      return structuredClone(queue);
    }
    if (command === "move_orchestration_queue_object") throw new Error("真实移动失败");
    return 0;
  }, { shouldMockEvents: true });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("waiting-b") != null).toBe(true);
  failReadback = true;
  await expect.poll(() => rowButton("waiting-b", "移出托管").disabled).toBe(false);
  rowButton("waiting-b", "移出托管").click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("无法回读实际归属");
  failReadback = false;
  [...document.querySelectorAll<HTMLButtonElement>("dialog button")].find(button => button.textContent === "重试读取")!.click();
  await expect.poll(() => document.querySelector("dialog")!.textContent).not.toContain("无法回读实际归属");
  expect(document.querySelector("dialog")!.textContent).toContain("已回读实际归属");
});

test("隐藏的未知等待对象不改变可见落点的保存锚点", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue = [
    queueObject("hidden", "waiting", { waitingPosition: 1 }),
    queueObject("visible-y", "waiting", { waitingPosition: 2 }),
    queueObject("outside-z", "outside"),
  ];
  const calls: Array<{ command: string; args: Record<string, unknown> }> = [];
  let failReadback = false;
  installIPC(async (command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_orchestration_queue") {
      if (failReadback) throw new Error("回读失败");
      return structuredClone(queue);
    }
    if (command === "advance_orchestration_object") throw new Error("真实推进失败");
    if (command === "move_orchestration_queue_object") {
      calls.push({ command, args: args as Record<string, unknown> });
      return { queue: structuredClone(queue), admitted: true, anchorMissing: false };
    }
    return 0;
  }, { shouldMockEvents: true });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("hidden") != null).toBe(true);
  failReadback = true;
  await expect.poll(() => rowButton("hidden", "现在推进").disabled).toBe(false);
  rowButton("hidden", "现在推进").click();
  await expect.poll(() => document.querySelector(".orchestration-queue__item[data-synthetic]")?.textContent).toContain("推进请求失败");
  expect(document.querySelector('[data-queue-zone="waiting"] .orchestration-queue__item')!.textContent).toContain("visible-y");

  const transfer = new DataTransfer();
  drag("dragstart", row("outside-z"), transfer);
  const waitingZone = document.querySelector<HTMLElement>('[data-queue-zone="waiting"]')!;
  const visible = document.querySelector<HTMLElement>('[data-queue-zone="waiting"] .orchestration-queue__item')!;
  drag("dragover", waitingZone, transfer, visible.getBoundingClientRect().top + 1);
  await expect.poll(() => waitingZone.querySelector(".orchestration-queue__placeholder") != null).toBe(true);
  expect(waitingZone.querySelectorAll(".orchestration-queue__item")[0]!.textContent).toContain("visible-y");
  drag("drop", waitingZone, transfer);
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]).toMatchObject({ command: "move_orchestration_queue_object", args: { id: "outside-z", target: "waiting", anchor: { kind: "change", id: "visible-y" } } });
});

test("托管外条目可键盘托付，失败保留诊断并允许重试", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue = [queueObject("outside", "outside", { members: [{ changeId: "outside", stage: "Running", group: null }] })];
  const calls: Array<{ operation: string; changeId?: string }> = [];
  let fail = true;
  mockIPC((command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "control_orchestration") {
      calls.push(args as { operation: string; changeId?: string });
      if (fail) throw new Error("真实托付失败");
      value.snapshot.tasks.push(task("outside"));
      queue[0]!.zone = "work";
      queue[0]!.members[0]!.group = "work";
      return null;
    }
    return 0;
  }, queue);
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("outside") != null).toBe(true);
  const adopt = rowButton("outside", "纳入托管");
  adopt.focus();
  await userEvent.keyboard("{Enter}");
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]).toMatchObject({ operation: "adopt", changeId: "outside" });
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("真实托付失败");
  expect(rowButton("outside", "纳入托管").disabled).toBe(false);
  fail = false;
  rowButton("outside", "纳入托管").click();
  await expect.poll(() => calls.length).toBe(2);
  await expect.poll(() => row("outside").closest("[data-queue-zone]")!.getAttribute("data-queue-zone")).toBe("work");
});

test("窄窗四区纵向排列，长列表在区内滚动", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue = Array.from({ length: 14 }, (_, index) => queueObject(`outside-${index}`, "outside", { title: `托管外 ${index}` }));
  mockIPC(command => command === "get_orchestration" ? structuredClone(value) : 0, queue);
  await page.viewport(600, 400);
  try {
    await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
    await openManagement();
    await expect.poll(() => document.querySelectorAll("[data-queue-zone]").length).toBe(4);
    const zone = (name: string) => document.querySelector<HTMLElement>(`[data-queue-zone="${name}"]`)!.getBoundingClientRect();
    const work = zone("work"), blocked = zone("blocked"), waiting = zone("waiting"), outside = zone("outside");
    expect(Math.abs(work.left - blocked.left)).toBeLessThanOrEqual(1);
    expect(blocked.top).toBeGreaterThanOrEqual(work.bottom - 1);
    expect(Math.abs(waiting.left - outside.left)).toBeLessThanOrEqual(1);
    expect(outside.top).toBeGreaterThanOrEqual(waiting.bottom - 1);
    const list = document.querySelector<HTMLElement>('[data-queue-zone="outside"] .orchestration-queue__list')!;
    expect(getComputedStyle(list).overflowY).toBe("auto");
    expect(list.scrollHeight).toBeGreaterThan(list.clientHeight);
    const surface = document.querySelector<HTMLElement>(".orchestration-dialog")!;
    const close = surface.querySelector<HTMLButtonElement>(".dialog-close-button")!;
    const expectFixedClose = () => {
      const bounds = surface.getBoundingClientRect();
      const button = close.getBoundingClientRect();
      expect(button.top - bounds.top).toBeCloseTo(12);
      expect(bounds.right - button.right).toBeCloseTo(12);
    };
    expectFixedClose();
    list.scrollIntoView({ block: "end" });
    list.scrollTop = list.scrollHeight;
    expect(list.scrollTop).toBeGreaterThan(0);
    expectFixedClose();
    expect(surface.querySelector(".dialog-reading-body")!.scrollTop).toBeGreaterThan(0);
    await userEvent.click(close);
    await expect.poll(() => document.querySelector(".orchestration-dialog")).toBeNull();
  } finally {
    await page.viewport(1280, 800);
  }
});
test("托管外 Draft 不提供纳管入口，Running 可托付且临时占用不计入工作名额", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  value.snapshot.configuration.workLimit = 1;
  value.snapshot.tasks = [{ ...task("temporary-work"), temporary: true }];
  const queue = [
    queueObject("draft-out", "outside"),
    queueObject("running-out", "outside", { members: [{ changeId: "running-out", stage: "Running", group: null }] }),
  ];
  const calls: Array<{ operation: string; changeId?: string }> = [];
  mockIPC((command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "control_orchestration") { calls.push(args as { operation: string; changeId?: string }); return null; }
    return 0;
  }, queue);
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("draft-out") != null).toBe(true);
  expect(optionalRowButton("draft-out", "纳入托管")).toBeUndefined();
  await expect.poll(() => optionalRowButton("running-out", "纳入托管")?.disabled).toBe(false);
  optionalRowButton("running-out", "纳入托管")!.click();
  await expect.poll(() => calls.length).toBe(1);
  expect(calls[0]).toMatchObject({ operation: "adopt", changeId: "running-out" });
});

test("较早的队列读不覆盖较新的移动回执", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue = [
    queueObject("waiting-a", "waiting", { waitingPosition: 1 }),
    queueObject("outside-c", "outside"),
  ];
  const stale = structuredClone(queue);
  let reads = 0;
  let delay = false;
  let pendingRead: ((items: QueueObject[]) => void) | undefined;
  installIPC(async (command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "get_orchestration_queue") {
      reads++;
      if (delay) { delay = false; return new Promise<QueueObject[]>(resolve => { pendingRead = resolve; }); }
      return structuredClone(queue);
    }
    if (command === "move_orchestration_queue_object") {
      const request = args as { id: string };
      const item = queue.find(object => object.id === request.id)!;
      item.zone = "waiting";
      item.waitingPosition = 1;
      queue.find(object => object.id === "waiting-a")!.waitingPosition = 2;
      return { queue: structuredClone(queue), admitted: true, anchorMissing: false };
    }
    return 0;
  }, { shouldMockEvents: true });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("outside-c") != null).toBe(true);
  delay = true;
  const readsBefore = reads;
  await emit("sdable-orchestration-updated", projectId);
  await expect.poll(() => pendingRead != null).toBe(true);
  expect(reads).toBe(readsBefore + 1);
  await expect.poll(() => optionalRowButton("outside-c", "插到等待首位")?.disabled).toBe(false);
  optionalRowButton("outside-c", "插到等待首位")!.click();
  await expect.poll(() => row("outside-c").closest("[data-queue-zone]")!.getAttribute("data-queue-zone")).toBe("waiting");
  pendingRead!(structuredClone(stale));
  await new Promise(resolve => setTimeout(resolve, 20));
  expect(row("outside-c").closest("[data-queue-zone]")!.getAttribute("data-queue-zone")).toBe("waiting");
});

test("暂停时托付登记保留，恢复后沿用同一任务", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const queue = [queueObject("paused", "outside", { members: [{ changeId: "paused", stage: "Ready", group: null }] })];
  let adoptions = 0;
  mockIPC((command) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "control_orchestration") {
      adoptions++;
      value.snapshot.tasks.push(task("paused"));
      queue[0]!.zone = "work";
      queue[0]!.members[0]!.group = "work";
      return null;
    }
    return 0;
  }, queue);
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => row("paused") != null).toBe(true);
  rowButton("paused", "纳入托管").click();
  await expect.poll(() => adoptions).toBe(1);
  expect(container!.querySelector(".orchestration-control")!.getAttribute("data-running")).toBe("false");
  await expect.poll(() => container!.textContent).toContain("工作 1/2");
  await expect.poll(() => row("paused").closest("[data-queue-zone]")!.getAttribute("data-queue-zone")).toBe("work");
  value.paused = false;
  await emit("sdable-orchestration-updated", projectId);
  await expect.poll(() => container!.querySelector(".orchestration-control")!.getAttribute("data-running")).toBe("true");
  expect(row("paused").closest("[data-queue-zone]")!.getAttribute("data-queue-zone")).toBe("work");
  expect(adoptions).toBe(1);
});

test("托管外为空时显示空态而不是读取失败", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  mockIPC(command => command === "get_orchestration" ? structuredClone(value) : 0);
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("没有托管外对象");
  expect(document.querySelector("dialog")!.textContent).not.toContain("项目队列读取失败");
  expect(container!.querySelector(".orchestration-control__title")).not.toBeNull();
});
