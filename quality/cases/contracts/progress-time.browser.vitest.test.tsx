import { beforeEach, expect, test, vi } from "vitest";
import { render as renderComponent } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { ExecutionSteps } from "../../../apps/desktop/src/features/actions/ExecutionSteps";
import { ExecutionDecisions } from "../../../apps/desktop/src/features/projects/ExecutionDecisions";
import type { ActionStep } from "../../../apps/desktop/src/types/action";
import type { HistoryStepLine, HistoryTimelineNode } from "../../../apps/desktop/src/types/history";
import { changeFixture } from "../../fixtures/data/domain-data";
import "../../../apps/desktop/src/styles/app.scss";

const historyReading = vi.hoisted(() => ({ value: {} }));
vi.mock("../../../apps/desktop/src/features/projects/history/useHistoryReading", () => ({ useHistoryReading: () => historyReading.value }));

let container: HTMLDivElement | undefined;
beforeEach(() => () => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

function mount(orientation: "horizontal" | "vertical") {
  container = document.createElement("div");
  container.style.width = "320px";
  document.body.append(container);
  return (steps: ActionStep[], identity = "exit-request") => renderComponent(
    <ExecutionSteps executionId={identity} locale="zh-CN" label="关闭进度" orientation={orientation} steps={steps} />, { container: container! },
  );
}
const title = (id: string) => container!.querySelector<HTMLElement>(`[data-step-id="${id}"] > .status-list__body > .status-list__title`)!;
const elapsed = (id: string) => title(id).querySelector(".status-list__elapsed")!.textContent;
function click(text: string) {
  const button = [...container!.querySelectorAll<HTMLButtonElement>("button")].find(item => (item.getAttribute("aria-label") ?? item.textContent)?.startsWith(text))!;
  expect(button).toBeDefined();
  flushSync(() => button.click());
  return button;
}

for (const orientation of ["horizontal", "vertical"] as const) {
  test(`${orientation}: independent elapsed text updates without snapshots and preserves reading, layout and original times`, async () => {
    vi.useFakeTimers({ toFake: ["Date", "setInterval", "clearInterval", "setTimeout", "clearTimeout"] });
    vi.setSystemTime(10_000);
    let render = mount(orientation);
    let steps: ActionStep[] = [
      { key: "project", label: "停止「测试项目」中的工作", status: "active", dependsOn: [], startedAtMs: 4000 },
      { key: "A", parentKey: "project", label: "等待 Agent 结束", status: "active", dependsOn: [], startedAtMs: 1000, detail: "原始收尾说明" },
      { key: "B", parentKey: "project", label: "停止项目预览服务与保留完整可读名称".repeat(3), status: "active", dependsOn: [], startedAtMs: 3000 },
      { key: "C", parentKey: "project", label: "后续保存", status: "pending", dependsOn: ["A"] },
    ];
    const initial = await render(steps);
    click("进度详情");
    expect(elapsed("A")).toBe("9.0秒");
    expect(elapsed("B")).toBe("7.0秒");
    expect(elapsed("project")).toBe("6.0秒");
    expect(elapsed("C")).toBe("用时未知");
    const heading = title("B").querySelector("strong")!;
    const time = title("B").querySelector<HTMLElement>("time")!;
    expect(Number.parseFloat(getComputedStyle(time).fontSize)).toBeLessThan(Number.parseFloat(getComputedStyle(heading).fontSize));
    expect(Number.parseFloat(getComputedStyle(time).opacity)).toBeLessThan(1);
    expect(Number.parseFloat(getComputedStyle(time).opacity)).toBeGreaterThan(0.5);
    expect(Math.abs(time.getBoundingClientRect().bottom - heading.getBoundingClientRect().bottom)).toBeLessThan(4);
    expect(heading.title).toBe(steps[2]!.label);
    expect(container!.scrollWidth).toBeLessThanOrEqual(container!.clientWidth + 1);

    const selected = title("A") as HTMLButtonElement;
    flushSync(() => selected.click());
    selected.focus();
    expect(selected.getAttribute("aria-expanded")).toBe("true");
    flushSync(() => vi.advanceTimersByTime(2000));
    expect(elapsed("A")).toBe("11.0秒");
    expect(elapsed("B")).toBe("9.0秒");
    expect(title("A")).toBe(selected);
    expect(document.activeElement).toBe(selected);
    expect(selected.getAttribute("aria-expanded")).toBe("true");

    steps = steps.map(step => step.key === "A" ? { ...step, status: "completed", finishedAtMs: 12_000 } : step);
    await render(steps);
    flushSync(() => vi.advanceTimersByTime(3000));
    expect(elapsed("A")).toBe("11.0秒");
    expect(elapsed("B")).toBe("12.0秒");
    expect(elapsed("project")).toBe("11.0秒");
    expect(selected.getAttribute("aria-expanded")).toBe("true");
    expect(container!.querySelectorAll(".status-list__elapsed")).toHaveLength(4);
    expect(container!.textContent).not.toMatch(/无依赖|无前置依赖/);

    click("后续保存");
    expect(container!.querySelector(".progress-drawer__content")!.textContent).toContain("实际前置 · 等待 Agent 结束");
    await initial.unmount();
    initial.container.remove();
    render = mount(orientation);
    await render(steps);
    click("进度详情");
    expect(elapsed("A")).toBe("11.0秒");
    expect(elapsed("B")).toBe("12.0秒");
    await render([{ key: "next", label: "新的实际工作", status: "active", dependsOn: [], startedAtMs: 14_000 }], "next-request");
    expect(elapsed("next")).toBe("1.0秒");
    expect(container!.querySelector('[data-step-id="A"]')).toBeNull();
  });
}

test("missing or invalid intervals stay unknown and finished history has no empty detail or ticking clock", async () => {
  vi.useFakeTimers({ toFake: ["Date", "setInterval", "clearInterval", "setTimeout", "clearTimeout"] });
  vi.setSystemTime(10_000);
  const render = mount("vertical");
  await render([
    { key: "unknown", label: "缺少开始", status: "active", dependsOn: [] },
    { key: "missing-end", label: "缺少完成", status: "completed", startedAtMs: 1000, dependsOn: [] },
    { key: "invalid", label: "无效记录", status: "completed", startedAtMs: 4000, finishedAtMs: 3000, dependsOn: [] },
    { key: "finished", label: "已完成", status: "completed", startedAtMs: 1000, finishedAtMs: 3500, dependsOn: [] },
  ]);
  click("进度详情");
  for (const id of ["unknown", "missing-end", "invalid"]) expect(elapsed(id)).toBe("用时未知");
  expect(elapsed("finished")).toBe("2.5秒");
  expect(container!.textContent).not.toContain("0.0秒");
  expect(vi.getTimerCount()).toBe(0);
  flushSync(() => vi.advanceTimersByTime(8000));
  expect(elapsed("finished")).toBe("2.5秒");
});

test("recorded history keeps its owner duration once and never clocks unfinished fragments or instant facts", async () => {
  vi.useFakeTimers({ toFake: ["Date", "setInterval", "clearInterval", "setTimeout", "clearTimeout"] });
  vi.setSystemTime(100_000);
  const slot = { loaded: true, pending: false, error: null, nextCursor: null, items: [] };
  const steps: HistoryStepLine[] = ([
    { id: "history-finished", key: "done", status: "completed", timeKind: "longRunning", endRecorded: true, endAtMs: 10_000, durationMs: 2500, fragment: false },
    { id: "history-unknown", key: "done", status: "completed", timeKind: "longRunning", endRecorded: true, endAtMs: 10_000, durationMs: null, fragment: false },
    { id: "history-instant", key: "done", status: "completed", timeKind: "instant", endRecorded: true, endAtMs: 10_000, durationMs: null, fragment: false },
    { id: "history-fragment", key: "done", status: "pending", timeKind: "longRunning", endRecorded: false, endAtMs: null, durationMs: null, fragment: true },
  ] as const).map((step, index) => ({ ...step, anchorEventId: `event:${index}`, firstSequence: index + 1 }));
  historyReading.value = {
    epoch: 1, mode: "timeline", metadata: null, raw: slot, details: {}, detail: vi.fn(),
    main: { ...slot, items: [{ id: "history", anchorEventId: "event", title: { zhCN: "历史执行", enUS: "History" },
      result: "succeeded", lane: "system", actor: null, endRecorded: true, endAtMs: 10_000, timeKind: "instant", durationMs: null,
      firstSequence: 1, orderSequence: 1, orderSlot: 0, display: "main", fragment: false, memberCount: 1, summariesTruncated: false,
      summaries: [], stepCount: steps.length, content: { kind: "event", eventKind: "observed" } } satisfies HistoryTimelineNode] },
    stepSlot: () => ({ ...slot, items: steps }), memberSlot: () => slot,
  };
  mount("vertical");
  await renderComponent(<ExecutionDecisions change={changeFixture({ id: "history", projectId: "p", stage: "Done" })} locale="zh-CN" active />, { container: container! });
  click("查看过程与原件");
  expect(elapsed("history-finished")).toBe("2.5秒");
  expect(elapsed("history-unknown")).toBe("用时未知");
  expect(container!.querySelectorAll(".status-list__elapsed")).toHaveLength(2);
  expect(container!.textContent?.match(/2\.5秒/g)).toHaveLength(1);
  click("进度详情");
  expect(document.body.textContent).toContain("未记录结束");
  expect(container!.textContent).toContain("结束 ");
  expect(vi.getTimerCount()).toBe(0);
  flushSync(() => vi.advanceTimersByTime(5000));
  expect(elapsed("history-finished")).toBe("2.5秒");
});

test("exit projection preserves unknown step relationships instead of asserting parallel closure", async () => {
  const render = mount("vertical");
  await render([
    { key: "project", label: "停止项目工作", status: "active", dependsOn: [] },
    { key: "stop", parentKey: "project", label: "停止项目任务", status: "active" },
    { key: "save", parentKey: "project", label: "保存项目状态", status: "active" },
  ]);
  click("进度详情");
  click("停止项目任务");
  expect(container!.textContent).toContain("执行关系未知");
  expect(container!.textContent).not.toContain("并行");
  expect(container!.textContent).not.toMatch(/无依赖|无前置依赖/);
});
