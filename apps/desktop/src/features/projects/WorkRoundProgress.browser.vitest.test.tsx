import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import type { WorkRoundProjection } from "../../lib/desktop";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { WorkRoundProgressTrack } from "./WorkRoundProgress";
import { newWorkRoundReading } from "./useWorkRoundReading";
import "../../styles/app.scss";
import "../../styles/appearance.scss";

const t = locales["zh-CN"];

let container: HTMLDivElement | undefined;
const openedSessions: string[] = [];
afterEach(async () => { await cleanupReact();   container = undefined; openedSessions.length = 0; await page.viewport(1280, 720); });
type HistoryRound = WorkRoundProjection["history"][number];
function round(input: Partial<HistoryRound> & Pick<HistoryRound, "roundId" | "ordinal">): HistoryRound {
  return { workerSessionId: `worker:${input.ordinal}`, reviewSessionId: null, submissionId: null,
    submissionStatus: null, submissionResultReason: null, submissionRequestKey: null, submissionCreatedAtMs: null,
    outcome: null, stopReason: null, reviewApproved: null, reviewReason: null,
    handoffId: null, handoffReason: null, handoffDelivered: null, createdAtMs: 1, closedAtMs: null, ...input };
}
function accepted(input: Partial<HistoryRound> & Pick<HistoryRound, "roundId" | "ordinal">): HistoryRound {
  return round({ submissionId: `submission:${input.roundId}`, reviewSessionId: `reviewer:${input.roundId}`, ...input });
}
function projection(history: HistoryRound[], current = history.at(-1)): WorkRoundProjection {
  return { round: current ? { ...current, role: current.outcome ? "closed" : current.reviewSessionId ? "reviewer" : "worker", expectedOutcome: "formalReview" } : null, history };
}
const reading = newWorkRoundReading();
async function render(value: WorkRoundProjection | null, playing = true, reason?: string, visible = true, composerHeight = 100) {
  if (!container) { container = document.body.appendChild(document.createElement("div"));  reading.positioned = false; reading.scrollTop = 0; reading.currentIntervalId = null; }
  container.style.cssText = "width:min(900px,100vw);height:580px";
  await renderReact(<ChatWorkspace scope="change" changeContext={null} title="Header" chatLabel="Discussion" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="Archive" sessionViews={[]}
    workRoundProgress={visible && <WorkRoundProgressTrack t={t} projection={value} control={{ playing, ...(reason ? { reason } : {}) }} reading={reading} onOpenSession={(sessionId) => openedSessions.push(sessionId)} />}>
    <div style={{ height: "100%", display: "flex", flexDirection: "column", minHeight: 0 }}><div data-transcript style={{ overflow: "auto", flex: 1 }}><div style={{ height: 2000 }}>Transcript</div></div><form className="assistant-composer" style={{ height: composerHeight, flex: "none", padding: 0 }}><textarea aria-label="Message" /></form></div>
  </ChatWorkspace>, { container: container! });
  return container;
}
function nodes() { return [...container!.querySelectorAll<HTMLButtonElement>(".work-round-progress__round .work-round-node")]; }
const popup = () => document.querySelector<HTMLElement>(".work-round-details");

test("真实中文结算节点及详情不宣称活动，暂停恢复不覆盖结果", async () => {
  for (const reviewSessionId of [null, "reviewer"]) {
    const settled = round({ roundId: "settled", ordinal: 2, outcome: "ready", reviewSessionId });
    for (const current of [null, { ...settled, roundId: "other", role: "worker" as const, expectedOutcome: "formalReview" as const },
      ...(["closed", "worker", "reviewer"] as const).map(role => ({ ...settled, role, expectedOutcome: "formalReview" as const }))]) {
      const value = { history: [settled], round: current };
      await render(value, false, "humanPaused");
      const node = nodes()[0]!;
      expect(node.getAttribute("aria-label")).toContain("已 Ready");
      expect(node.getAttribute("aria-label")).not.toMatch(/工作中|复核中/);
      await userEvent.click(node);
      await expect.poll(() => popup()?.textContent).toContain(reviewSessionId ? "worker → reviewer" : "worker");
      expect(popup()!.textContent).not.toMatch(/工作中|复核中/);
      await userEvent.keyboard("{Escape}");
      await render(value);
      expect(nodes()[0]!.getAttribute("aria-label")).toContain("已 Ready");
      expect(container!.querySelector(".work-round-progress__paused")).toBeNull();
    }
  }
});

test("第一轮因验证基线变化交接时，节点结果与正式复核结论分别展示", async () => {
  const first = accepted({ roundId: "first", ordinal: 0, outcome: "rejected", reviewApproved: true,
    submissionResultReason: "basisChanged", handoffReason: "mechanicalGap" });
  const second = round({ roundId: "second", ordinal: 1 });
  await render(projection([first, second]));
  const [settled, working] = nodes();
  expect(settled!.getAttribute("aria-label")).toContain("验证基线变化");
  expect(working!.getAttribute("aria-label")).not.toContain("验证基线变化");
  await userEvent.click(settled!);
  await expect.poll(() => popup()?.textContent).toContain("验证基线变化");
  expect(popup()!.textContent).toContain("复核通过");
  expect(popup()!.textContent).not.toContain("复核未通过");
});

test("轮次详情底部按实际绑定打开该区间角色会话，缺少 reviewer 时仅显示 worker", async () => {
  const first = accepted({ roundId: "first", ordinal: 0, workerSessionId: "worker:first", reviewSessionId: "reviewer:first" });
  const second = round({ roundId: "second", ordinal: 1, workerSessionId: "worker:second", reviewSessionId: null });
  await render(projection([first, second], second));
  const roleButtons = () => [...(popup()?.querySelectorAll<HTMLButtonElement>(".work-round-details__roles button") ?? [])];

  await userEvent.click(nodes()[0]!);
  await expect.poll(() => roleButtons().length).toBe(2);
  expect(roleButtons().map(button => button.textContent)).toEqual(["worker", "reviewer"]);
  await userEvent.click(roleButtons()[1]!);
  expect(openedSessions).toEqual(["reviewer:first"]);
  await userEvent.click(roleButtons()[0]!);
  expect(openedSessions).toEqual(["reviewer:first", "worker:first"]);

  await userEvent.keyboard("{Escape}");
  await expect.poll(popup).toBeNull();
  await userEvent.click(nodes()[1]!);
  await expect.poll(() => roleButtons().length).toBe(1);
  expect(roleButtons().map(button => button.textContent)).toEqual(["worker"]);
  await userEvent.click(roleButtons()[0]!);
  expect(openedSessions).toEqual(["reviewer:first", "worker:first", "worker:second"]);

  await userEvent.click(nodes()[0]!);
  await expect.poll(() => roleButtons().length).toBe(2);
  roleButtons()[1]!.focus();
  await userEvent.keyboard("{Enter}");
  expect(openedSessions.at(-1)).toBe("reviewer:first");
  await userEvent.keyboard(" ");
  expect(openedSessions).toHaveLength(5);
  expect(openedSessions.at(-1)).toBe("reviewer:first");
});

test("同一区间换人按接手顺序区分入口，受理后才显示送审序号", async () => {
  const superseded = round({ roundId: "handoff", ordinal: 0, workerSessionId: "worker:first", outcome: "superseded" });
  const acceptedRound = accepted({ roundId: "submitted", ordinal: 1, workerSessionId: "worker:second", reviewSessionId: "reviewer:one" });
  await render(projection([superseded, acceptedRound], acceptedRound));
  expect(nodes()).toHaveLength(1);
  expect(nodes()[0]!.textContent).toContain(t.workRoundSubmissionNumber(1));
  expect(nodes()[0]!.textContent).not.toContain(t.workRoundActivityRevising);
  await userEvent.click(nodes()[0]!);
  const roleButtons = () => [...(popup()?.querySelectorAll<HTMLButtonElement>(".work-round-details__roles button") ?? [])];
  await expect.poll(() => roleButtons().length).toBe(3);
  expect(roleButtons().map(button => button.textContent)).toEqual(["worker 1", "worker 2", "reviewer"]);
  await userEvent.click(roleButtons()[0]!);
  await userEvent.click(roleButtons()[1]!);
  expect(openedSessions).toEqual(["worker:first", "worker:second"]);
});

test("未受理区间显示实现中或修改中，换人和重试不追加方块", async () => {
  const first = accepted({ roundId: "first", ordinal: 0 });
  const retry = round({ roundId: "retry", ordinal: 1, workerSessionId: first.workerSessionId });
  const handoff = round({ roundId: "handoff", ordinal: 2, workerSessionId: "worker:second", outcome: "superseded" });
  const rework = round({ roundId: "rework", ordinal: 3, workerSessionId: "worker:third" });
  await render(projection([first, retry, handoff, rework], rework));
  expect(nodes()).toHaveLength(2);
  expect(nodes()[0]!.textContent).toContain(t.workRoundSubmissionNumber(1));
  expect(nodes()[1]!.textContent).toContain(t.workRoundActivityRevising);
  expect(nodes()[1]!.textContent).not.toContain(t.workRoundSubmissionNumber(2));
});

test.each(["toString", "constructor", "__proto__"])("真实节点渲染保留未知 %s outcome、submission、stopReason 与控制原因", async value => {
  const settled: HistoryRound = JSON.parse(JSON.stringify({ ...round({ roundId: "unknown", ordinal: 0 }), outcome: value, submissionStatus: value, stopReason: value }));
  await render({ history: [settled], round: null }, false, value);
  expect(nodes()).toHaveLength(1);
  expect(nodes()[0]!.querySelector(".work-round-node__symbol")?.textContent).toBe("?");
  expect(nodes()[0]!.getAttribute("aria-label")).toContain(value);
  await userEvent.click(nodes()[0]!);
  await expect.poll(() => popup()?.querySelectorAll("dd").length).toBeGreaterThan(0);
  expect([...popup()!.querySelectorAll("dd")].map(item => item.textContent)).toContain(value);
  expect([...popup()!.querySelectorAll("dd")].filter(item => item.textContent === value)).toHaveLength(3);
  await userEvent.keyboard("{Escape}");
  const pause = container!.querySelector<HTMLButtonElement>(".work-round-progress__paused button")!;
  expect(pause.getAttribute("aria-label")).toBe(value);
  await userEvent.click(pause);
  await expect.poll(() => popup()?.textContent).toContain(value);
  await userEvent.keyboard("{Escape}");
  const active = round({ roundId: "active", ordinal: 1 });
  const unknownCurrent: NonNullable<WorkRoundProjection["round"]> = JSON.parse(JSON.stringify({ ...active, role: "worker", expectedOutcome: value }));
  await render({ history: [active], round: unknownCurrent });
  expect(nodes()[0]!.textContent).toContain(t.workRoundActivityImplementing);
  expect(nodes()[0]!.getAttribute("aria-label")).not.toContain(value);
  await userEvent.click(nodes()[0]!);
  await expect.poll(() => popup()?.textContent).toContain(value);
});

test("空历史无节点；真实 identity、ordinal 与按送审区间分组", async () => {
  expect((await render(null)).querySelector(".work-round-progress")).toBeNull();
  expect((await render(projection([]))).querySelector(".work-round-progress")).toBeNull();
  const first = accepted({ roundId: "a", ordinal: 0, outcome: "incomplete", reviewApproved: false, reviewReason: "missing proof", handoffReason: "workerCompletedWithoutCommand" });
  const last = accepted({ roundId: "b", ordinal: 3, reviewSessionId: "review" });
  await render(projection([last, first], last));
  expect(nodes()).toHaveLength(2);
  expect(nodes()[0]!.getAttribute("aria-label")).toContain("missing proof");
  expect(nodes()[0]!.getAttribute("aria-label")).toContain(t.workRoundHandoff("workerCompletedWithoutCommand"));
  expect(nodes()[1]!.getAttribute("aria-current")).toBe("step");
  expect(nodes()[1]!.textContent).toContain(t.workRoundSubmissionNumber(2));
  await render({ ...projection([first]), round: { ...projection([last]).round!, roundId: "absent" } });
  expect(container!.querySelector('[aria-current="step"]')).toBeNull();
});

test("两排轮次节点仅在推进时强调当前格；查阅历史保留会话草稿", async () => {
  const previous = accepted({ roundId: "previous", ordinal: 0, outcome: "stopped" });
  const current = accepted({ roundId: "current", ordinal: 1, submissionId: "s", reviewSessionId: "reviewer" });
  const value = projection([previous, current]);
  const appearance = document.documentElement.dataset;
  const previousMotion = appearance.reducedMotion;
  onTestFinished(() => {
    if (previousMotion === undefined) delete appearance.reducedMotion;
    else appearance.reducedMotion = previousMotion;
  });
  appearance.reducedMotion = "false";
  await render(value);
  const [historyNode, currentNode] = nodes();
  const ticks = (node: HTMLButtonElement) => [...node.querySelectorAll(".work-round-node__ticks i")];
  const cells = ticks(currentNode!);
  expect(cells).toHaveLength(4);
  expect(currentNode!.textContent).toContain(t.workRoundSubmissionNumber(2));
  const historyLabel = historyNode!.querySelector(".work-round-node__label")!;
  expect(historyLabel.textContent).toContain(t.workRoundSubmissionNumber(1));
  expect(historyLabel.getBoundingClientRect().bottom).toBeLessThan(ticks(historyNode!)[0]!.getBoundingClientRect().top);
  expect(cells[2]!.clientHeight).toBeGreaterThan(cells[0]!.clientHeight);
  expect(cells.map(cell => getComputedStyle(cell).animationName !== "none")).toEqual([false, false, true, false]);
  expect(ticks(historyNode!).every(cell => getComputedStyle(cell).animationName === "none")).toBe(true);

  appearance.reducedMotion = "true";
  expect(getComputedStyle(cells[2]!).animationName).toBe("none");
  expect(cells[2]!.clientHeight).toBeGreaterThan(cells[0]!.clientHeight);
  appearance.reducedMotion = "false";
  await render(value, false, "humanPaused");
  expect(getComputedStyle(ticks(nodes()[1]!)[2]!).animationName).toBe("none");

  const composer = container!.querySelector("textarea")!;
  await userEvent.fill(composer, "continue here");
  await userEvent.click(nodes()[0]!);
  await expect.poll(() => popup()?.textContent).toContain(t.workRoundOutcomeStopped);
  expect(nodes()[1]!.getAttribute("aria-current")).toBe("step");
  expect(container!.querySelector("textarea")?.value).toBe("continue here");
});

test.each(["ready", "rejected", "blocked", "failed", "stopped", "incomplete", "superseded", "futureOutcome"])("结论 %s 保留自身详情与真实阶段", async outcome => {
  await render(projection([round({ roundId: "a", ordinal: 0, outcome, stopReason: "original-stop", closedAtMs: 2 })]));
  await userEvent.click(nodes()[0]!);
  await expect.poll(() => popup()?.textContent).toContain("original-stop");
  if (outcome === "futureOutcome") expect(nodes()[0]!.getAttribute("aria-label")).toContain(outcome);
});

test("hover/focus 预览，激活固定和再次关闭；Escape 返回后不重开", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => { vi.useRealTimers(); });
  await render(projection([accepted({ roundId: "a", ordinal: 0 }), accepted({ roundId: "b", ordinal: 1 })]));
  container!.querySelector("textarea")!.focus();
  await userEvent.hover(nodes()[0]!);
  await expect.poll(popup).not.toBeNull();
  const original = popup()!.textContent;
  await userEvent.hover(popup()!);
  expect(popup()?.textContent).toBe(original);
  await userEvent.keyboard("{Escape}");
  await expect.poll(popup).toBeNull();
  await expect.poll(() => document.activeElement === nodes()[0]).toBe(true);
  await userEvent.hover(container!.querySelector("textarea")!);
  await userEvent.hover(nodes()[0]!);
  await expect.poll(popup).not.toBeNull();
  await userEvent.click(nodes()[0]!);
  await userEvent.tab();
  expect(popup()!.contains(document.activeElement)).toBe(true);
  await userEvent.hover(container!.querySelector("textarea")!);
  expect(popup()?.textContent).toBe(original);
  await userEvent.keyboard("{Escape}");
  await expect.poll(popup).toBeNull();
  expect(document.activeElement).toBe(nodes()[0]);
  await vi.advanceTimersByTimeAsync(250);
  expect(popup()).toBeNull();
  await userEvent.keyboard("{Enter}");
  await expect.poll(popup).not.toBeNull();
  await userEvent.keyboard(" ");
  await expect.poll(popup).toBeNull();
  await userEvent.click(nodes()[1]!);
  await expect.poll(popup).not.toBeNull();
  await userEvent.click(page.getByRole("button", { name: t.close, exact: true }));
  await expect.poll(popup).toBeNull();
  expect(document.activeElement).toBe(nodes()[1]);
  await userEvent.click(nodes()[1]!);
  await userEvent.click(container!.querySelector("textarea")!);
  await expect.poll(popup).toBeNull();
  expect(document.activeElement).toBe(container!.querySelector("textarea"));
});

test("focus 切换只打开一份，删除目标或隐藏后不遗留浮层", async () => {
  const a = accepted({ roundId: "a", ordinal: 0 }), b = accepted({ roundId: "b", ordinal: 1 });
  await render(projection([a, b]));
  nodes()[0]!.focus();
  await expect.poll(popup).not.toBeNull();
  nodes()[1]!.focus();
  await expect.poll(() => document.querySelectorAll(".work-round-details").length).toBe(1);
  await expect.poll(() => nodes()[1]!.getAttribute("aria-expanded")).toBe("true");
  expect(nodes()[1]!.getAttribute("aria-controls")).toBe(popup()!.id);
  await render(projection([a]));
  await expect.poll(popup).toBeNull();
  await userEvent.click(nodes()[0]!);
  await render(projection([a]), true, undefined, false);
  await expect.poll(popup).toBeNull();
});

test("暂停属于列表外，空当前保留结算与未知原因", async () => {
  const value = projection([round({ roundId: "a", ordinal: 0, outcome: "blocked" })]); value.round = null;
  await render(value, false, "futurePause");
  expect(nodes()).toHaveLength(1);
  expect(nodes()[0]!.getAttribute("aria-label")).toContain(t.workRoundOutcomeBlocked);
  const paused = container!.querySelector<HTMLButtonElement>(".work-round-progress__paused button")!;
  expect(paused.textContent).toContain("futurePause");
  await userEvent.click(paused);
  await expect.poll(() => popup()?.textContent).toContain("futurePause");
});

test("长历史保持滚动；隐藏返回同身份保留，新 identity 只定位轨道", async () => {
  const rounds = Array.from({ length: 80 }, (_, ordinal) => accepted({ roundId: `r${ordinal}`, ordinal, outcome: ordinal < 79 ? "ready" : null }));
  const value = projection(rounds);
  await render(value);
  let track = container!.querySelector<HTMLElement>(".work-round-progress")!;
  expect(nodes()).toHaveLength(80);
  expect(track.scrollTop).toBeGreaterThan(0);
  track.scrollTop = 120; track.dispatchEvent(new Event("scroll"));
  await render({ ...value }); expect(track.scrollTop).toBe(120);
  await render(value, true, undefined, false);
  await render(value);
  track = container!.querySelector<HTMLElement>(".work-round-progress")!;
  expect(track.scrollTop).toBe(120);
  const next = round({ roundId: "next", ordinal: 80 });
  await render(projection([...rounds, next]));
  expect(track.scrollTop).toBeGreaterThan(120);
  expect(container!.querySelector("[data-transcript]")!.scrollTop).toBe(0);
  expect(window.scrollY).toBe(0);
});

test("同一80轮首末长详情避开 Header 与增高的 Composer，正文可达末端", async () => {
  const width = 900;
  await page.viewport(width, 720);
  const longReason = "Long reason / 原因 ".repeat(200) + "END-OF-REASON";
  const value = projection(Array.from({ length: 80 }, (_, ordinal) => accepted({
    roundId: `geometry:${ordinal}`, ordinal, reviewApproved: false,
    reviewReason: longReason, outcome: "rejected",
  })));
  await render(value, true, undefined, true, 180);
  const transcript = container!.querySelector<HTMLElement>("[data-transcript]")!;
  transcript.scrollTop = 120;
  const check = () => {
    const bounds = popup()!.getBoundingClientRect();
    expect(bounds.left).toBeGreaterThanOrEqual(0);
    expect(bounds.right).toBeLessThanOrEqual(width);
    expect(bounds.top).toBeGreaterThanOrEqual(container!.querySelector("header")!.getBoundingClientRect().bottom);
    expect(bounds.bottom).toBeLessThanOrEqual(container!.querySelector(".assistant-composer")!.getBoundingClientRect().top);
    for (const element of [popup()!.querySelector("header")!, popup()!.querySelector("button")!]) {
      const part = element.getBoundingClientRect();
      expect(part.top).toBeGreaterThanOrEqual(bounds.top);
      expect(part.bottom).toBeLessThanOrEqual(bounds.bottom);
    }
    expect(transcript.scrollTop).toBe(120);
    expect(window.scrollY).toBe(0);
  };
  const originalFontSize = document.documentElement.style.fontSize;
  try {
    for (const ordinal of [0, 79]) {
      await render(value, true, undefined, true, 180);
      const track = container!.querySelector<HTMLElement>(".work-round-progress")!;
      track.scrollTop = ordinal === 0 ? 0 : track.scrollHeight;
      await userEvent.click(nodes()[ordinal]!);
      await expect.poll(() => popup()?.getBoundingClientRect().height ?? 0).toBeGreaterThan(0);
      await expect.poll(() => { check(); return true; }).toBe(true);
      await userEvent.tab();
      expect(popup()!.contains(document.activeElement)).toBe(true);
      await userEvent.tab();
      expect(document.activeElement).toBe(popup()!.querySelector(".work-round-details__body"));
      document.documentElement.style.fontSize = "20px";
      await render(value, true, undefined, true, 240);
      await expect.poll(() => popup()!.getBoundingClientRect().bottom).toBeLessThanOrEqual(container!.querySelector(".assistant-composer")!.getBoundingClientRect().top);
      check();
      const body = popup()!.querySelector<HTMLElement>(".work-round-details__body")!;
      body.focus(); body.scrollTop = body.scrollHeight;
      expect(body.textContent).toContain("END-OF-REASON");
      expect(body.scrollTop + body.clientHeight).toBeGreaterThanOrEqual(body.scrollHeight - 1);
      expect(body.scrollTop).toBeGreaterThan(0);
      expect(track.getBoundingClientRect().width).toBeLessThan(188);
      expect(nodes()[ordinal]!.getBoundingClientRect().width).toBeGreaterThanOrEqual(24);

      await userEvent.click(popup()!.querySelector<HTMLButtonElement>("button")!);
      await expect.poll(popup).toBeNull();
      await expect.poll(() => document.activeElement).toBe(nodes()[ordinal]);
      expect(transcript.scrollTop).toBe(120);
      document.documentElement.style.fontSize = originalFontSize;
    }
  } finally {
    document.documentElement.style.fontSize = originalFontSize;
  }
});
