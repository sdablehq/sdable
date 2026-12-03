import { afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { locales } from "../../i18n/locales";
import { agentSessionFixture, changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { ProjectChatWorkspace } from "./ProjectChatWorkspace";
import { getProjectionSignal } from "../../actions/subscriptions";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import "../../styles/app.scss";


let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   container = undefined; clearMocks(); });
const t = locales["zh-CN"];
function harness(historyCount = 1, bindings?: { workers?: string[]; reviewers?: Array<string | null>; accepted?: boolean }) {
  const projectId = crypto.randomUUID();
  const change = changeFixture({ id: "change", projectId, stage: "Running" });
  const session = (id: string) => agentSessionFixture({ id, projectId, adapter: "codex", status: "disconnected", subject: { kind: "change", changeId: change.id } });
  const worker = session("worker"), ordinary = session("ordinary");
  const boundSessions = [...new Set([...(bindings?.workers ?? []), ...(bindings?.reviewers ?? []).filter((id): id is string => id != null)])]
    .filter(id => id !== worker.id && id !== ordinary.id).map(session);
  const otherChange = { ...session("other-change-worker"), subject: { kind: "change" as const, changeId: "other-change" } };
  const otherProject = { ...session("other-project-worker"), projectId: crypto.randomUUID() };
  const sessions = [worker, ordinary, ...boundSessions, otherChange, otherProject];
  let currentIndex = historyCount - 1;
  let historyReads = 0, navigationFailure = false, historyFailure = true, bound = true;
  const mutations: string[] = [];
  const opened: Array<[string, string]> = [];
  const historyRound = { roundId: "round", ordinal: 0, workerSessionId: worker.id, reviewSessionId: null,
    submissionId: null, submissionStatus: null, submissionResultReason: null, submissionRequestKey: null, submissionCreatedAtMs: null,
    outcome: null, stopReason: null, reviewApproved: null, reviewReason: null,
    handoffId: null, handoffReason: null, handoffDelivered: null, createdAtMs: 1, closedAtMs: null };
  mockIPC((command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ changeId: change.id });
    if (command === "get_session_navigation_projection") {
      if (navigationFailure) return Promise.reject("navigation-original-error");
      const selected = sessions.find(item => item.id === (args as { sessionId: string }).sessionId)!;
      return { session: selected, sessionViews: [], eventCount: 1, unreadCount: 0, activeTurn: false,
        workRound: bound && selected !== ordinary ? { historical: false, commandsIntercepted: false } : null };
    }
    if (command === "get_work_round_projection") {
      historyReads++;
      if (historyFailure) return Promise.reject("history-original-error");
      const history = Array.from({ length: historyCount }, (_, ordinal) => {
        const reviewSessionId = bindings?.reviewers?.[ordinal] ?? (bindings?.accepted ? `reviewer-${ordinal}` : null);
        return { ...historyRound, roundId: historyCount === 1 ? "round" : `round-${ordinal}`, ordinal,
          workerSessionId: bindings?.workers?.[ordinal] ?? worker.id, reviewSessionId,
          submissionId: reviewSessionId ? `submission-${ordinal}` : null };
      });
      return { round: { ...history[currentIndex], role: "worker", expectedOutcome: "readyOrBlockerCommand" }, history };
    }
    if (command === "read_project_plan_entry") return { epoch: "fixture-epoch", sessionRevision: 0, available: false };
    mutations.push(command); throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div")); container.style.cssText = "width:600px;height:500px";
  const noop = () => {};
  const render = async (selectedSession: typeof worker | null = worker, active = true, viewedSubagent = false, workspaceKey = "shared") => (await renderReact(<ProjectChatWorkspace key={workspaceKey} projectId={selectedSession?.projectId ?? projectId} active={active}
    chatSurface={selectedSession ? { kind: "established", sessionId: selectedSession.id } : { kind: "draft", draft: { instanceId: "draft", sessionSpace: "changes", subject: { kind: "change", changeId: change.id }, trigger: "changeNewSession" } }}
    selectedSession={selectedSession} viewedSubagent={viewedSubagent ? session("child") : null} changes={[change]} t={t} locale="zh-CN" sending={false} archivingSessionId={null}
    content={<textarea aria-label="Message" />} onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop}
    onOpenSession={(changeId, sessionId) => opened.push([changeId, sessionId])} onArchive={noop} />, { container: container! }));
  const publish = async () => emit("sdable-projection-invalidated", { revision: getProjectionSignal().revision + 1, projectId, resourceId: change.id, domain: "change", coordinatorOnly: true,
    workRoundHistory: { boundSessionId: worker.id, roundIds: ["round"] } });
  return { worker, ordinary, otherChange, otherProject, render, publish, mutations, opened, reads: () => historyReads,
    setCurrent: (index: number) => { currentIndex = index; },
    failHistory: (value: boolean) => { historyFailure = value; }, failNavigation: () => { navigationFailure = true; }, unbind: () => { bound = false; }, bind: () => { bound = true; } };
}
const track = () => container!.querySelector(".work-round-progress");
const diagnostic = () => container!.querySelector(".work-round-history-diagnostic");
const retry = () => [...container!.querySelectorAll("button")].find(button => button.textContent === t.retry)!;

test("真实挂载入口：首次失败无空列，旧历史失败可读，重试恢复并清除自身错误", async () => {
  const h = harness(); await h.render();
  await expect.poll(diagnostic).not.toBeNull();
  expect(container!.textContent).toContain(t.workRoundHistoryReadFailed);
  expect(container!.textContent).toContain("history-original-error");
  expect(track()).toBeNull();
  expect(container!.querySelector(".chat-workspace__conversation--with-work-round")).toBeNull();
  h.failHistory(false); await userEvent.click(retry());
  await expect.poll(track).not.toBeNull();
  expect(diagnostic()).toBeNull();
  h.failHistory(true); await h.publish();
  await expect.poll(diagnostic).not.toBeNull();
  expect(container!.textContent).toContain(t.workRoundHistoryStale);
  expect(track()!.querySelectorAll(".work-round-node")).toHaveLength(1);
  await userEvent.click(track()!.querySelector("button")!);
  await expect.poll(() => document.querySelector(".work-round-details")).not.toBeNull();
  h.failHistory(false); await userEvent.click(retry());
  await expect.poll(diagnostic).toBeNull();
  expect(h.mutations).toEqual([]);
  await h.render(h.ordinary);
  await expect.poll(track).toBeNull(); expect(diagnostic()).toBeNull();
  const reads = h.reads(); await h.publish(); expect(h.reads()).toBe(reads);
  expect(document.querySelector(".work-round-details")).toBeNull();
});

test("普通、未选中、隐藏及导航无法确认时不读历史或显示局部错误", async () => {
  const h = harness(); await h.render(h.ordinary);
  expect(h.reads()).toBe(0); expect(diagnostic()).toBeNull(); expect(track()).toBeNull();
  await h.render(null); expect(h.reads()).toBe(0); expect(track()).toBeNull();
  await h.render(h.worker, false); await h.publish(); expect(h.reads()).toBe(0);
  h.failNavigation(); await h.render(h.worker);
  await expect.poll(() => container!.textContent).toContain("navigation-original-error");
  expect(h.reads()).toBe(0); expect(diagnostic()).toBeNull(); expect(track()).toBeNull();
});

test("轮次详情角色入口按该轮绑定请求导航，不派发也不改变轮次控制", async () => {
  const h = harness(2, { workers: ["worker:first", "worker:second"], reviewers: ["reviewer:first", null] });
  h.failHistory(false); await h.render();
  await expect.poll(() => track()?.querySelectorAll(".work-round-node").length).toBe(2);
  const nodes = () => [...track()!.querySelectorAll<HTMLButtonElement>(".work-round-node")];
  const roles = () => [...(document.querySelector(".work-round-details")?.querySelectorAll<HTMLButtonElement>(".work-round-details__roles button") ?? [])];
  await userEvent.click(nodes()[0]!);
  await expect.poll(() => roles().length).toBe(2);
  expect(roles().map(button => button.textContent)).toEqual(["worker", "reviewer"]);
  await userEvent.click(roles()[1]!);
  expect(h.opened).toEqual([["change", "reviewer:first"]]);
  await userEvent.click(roles()[0]!);
  expect(h.opened).toEqual([["change", "reviewer:first"], ["change", "worker:first"]]);
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => document.querySelector(".work-round-details")).toBeNull();
  await userEvent.click(nodes()[1]!);
  await expect.poll(() => roles().length).toBe(1);
  expect(roles().map(button => button.textContent)).toEqual(["worker"]);
  await userEvent.click(roles()[0]!);
  expect(h.opened.at(-1)).toEqual(["change", "worker:second"]);
  expect(h.mutations).toEqual([]);
});

const scrollHistory = (top: number) => {
  const element = track() as HTMLElement;
  element.scrollTop = top;
  element.dispatchEvent(new Event("scroll"));
};

test("生产会话owner按完整身份保留80轮阅读：普通会话、草稿、隐藏及工作区重挂载返回", async () => {
  const h = harness(80, { accepted: true }); h.failHistory(false); await h.render();
  await expect.poll(() => track()?.querySelectorAll(".work-round-node").length).toBe(80);
  expect((track() as HTMLElement).scrollTop).toBeGreaterThan(120);
  scrollHistory(120);
  await userEvent.click(track()!.querySelector("button")!);
  await expect.poll(() => document.querySelector(".work-round-details")).not.toBeNull();
  scrollHistory(120);
  await h.render(h.ordinary);
  await expect.poll(track).toBeNull();
  expect(diagnostic()).toBeNull();
  expect(container!.querySelector(".chat-workspace__conversation--with-work-round")).toBeNull();
  expect(document.querySelector(".work-round-details")).toBeNull();
  const ordinaryReads = h.reads(); await h.publish(); expect(h.reads()).toBe(ordinaryReads);
  await h.render();
  await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBe(120);
  await h.render(null); await expect.poll(track).toBeNull();
  const draftReads = h.reads(); await h.publish(); expect(h.reads()).toBe(draftReads);
  await h.render(); await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBe(120);
  await h.render(h.worker, false); await expect.poll(track).toBeNull();
  const hiddenReads = h.reads(); await h.publish(); expect(h.reads()).toBe(hiddenReads);
  await h.render(); await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBe(120);
  await h.render(h.ordinary, true, false, "outside-change"); await expect.poll(track).toBeNull();
  await h.render(h.worker, true, false, "returned-change");
  await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBe(120);
  expect(document.querySelector(".work-round-details")).toBeNull();
  expect(h.mutations).toEqual([]);
});

test("生产会话owner隔离Project/Change阅读；同identity恢复不定位，新identity才定位，解绑清除位置", async () => {
  const h = harness(80, { accepted: true }); h.failHistory(false); await h.render();
  await expect.poll(track).not.toBeNull(); scrollHistory(120);
  await h.render(h.otherChange, true, false, "other-change");
  await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBeGreaterThan(120);
  scrollHistory(240);
  await h.render(h.otherProject, true, false, "other-project");
  await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBeGreaterThan(240);
  scrollHistory(360);
  await h.render(h.worker, true, false, "original");
  await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBe(120);
  await h.render(h.otherChange, true, false, "other-change-return");
  await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBe(240);
  await h.render(h.otherProject, true, false, "other-project-return");
  await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBe(360);
  await h.render(h.worker, true, false, "original-return");
  await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBe(120);
  h.failHistory(true); await h.publish();
  await expect.poll(diagnostic).not.toBeNull();
  expect((track() as HTMLElement).scrollTop).toBe(120);
  h.failHistory(false); await userEvent.click(retry());
  await expect.poll(diagnostic).toBeNull(); expect((track() as HTMLElement).scrollTop).toBe(120);
  await h.render(h.ordinary); await expect.poll(track).toBeNull();
  h.setCurrent(60); await h.render();
  await expect.poll(() => track()?.querySelector('[aria-current="step"]')?.getAttribute("aria-label")).toContain(t.workRoundSubmissionNumber(61));
  await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBeGreaterThan(120);
  const currentRect = track()!.querySelector('[aria-current="step"]')!.getBoundingClientRect();
  const trackRect = track()!.getBoundingClientRect();
  expect(Math.round(currentRect.top)).toBeGreaterThanOrEqual(Math.round(trackRect.top));
  expect(Math.round(currentRect.bottom)).toBeLessThanOrEqual(Math.round(trackRect.bottom));
  scrollHistory(120); h.unbind(); await h.publish(); await expect.poll(track).toBeNull();
  h.bind(); await h.publish(); await expect.poll(() => (track() as HTMLElement | null)?.scrollTop).toBeGreaterThan(120);
  expect(h.mutations).toEqual([]);
});
