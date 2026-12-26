import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import {
  ReadyRequirementSummaryCard,
  ReadyRequirementSummaryContext,
  useReadyRequirementSummaries,
} from "./ReadyRequirementSummary";
import "../../styles/app.scss";

type Card = { id: string; revision: number; stage: "Ready"; candidateBasis: string; reviewRevision: number };

let container: HTMLElement | undefined;
afterEach(async () => { await cleanupReact(); container?.remove(); container = undefined; clearMocks(); });

function Harness({ projectId, cards, enabled = true, onOpen }: {
  projectId: string; cards: Card[]; enabled?: boolean; onOpen?: (id: string) => void;
}) {
  const summaries = useReadyRequirementSummaries(projectId, cards.map(card => ({ changeId: card.id, revision: card.revision, candidateBasis: card.candidateBasis, reviewRevision: card.reviewRevision })), enabled);
  return <ReadyRequirementSummaryContext.Provider value={summaries}>
    {cards.map(card => <article key={card.id} data-card={card.id}>
      <button type="button" data-open={card.id} onClick={() => onOpen?.(card.id)}>open</button>
      <ReadyRequirementSummaryCard change={card} locale="zh-CN" />
    </article>)}
  </ReadyRequirementSummaryContext.Provider>;
}

const summary = (approved: number, notApproved: number, unverified: number) => ({ approved, notApproved, unverified });
const card = (id: string, revision = 1, candidateBasis = `candidate:${id}`, reviewRevision = 1): Card => ({ id, revision, stage: "Ready", candidateBasis, reviewRevision });

test("可见 Ready 卡片按批次读取一次摘要，区分真实零项与未知", async () => {
  const requests: string[][] = [];
  mockIPC(async (command, payload) => {
    if (command !== "read_ready_requirement_summaries") throw new Error(`Unexpected IPC: ${command}`);
    const { projectId, changeIds } = payload as { projectId: string; changeIds: string[] };
    expect(projectId).toBe("P");
    requests.push(changeIds);
    return changeIds.map(id => ({
      changeId: id, revision: 1, candidateBasis: `candidate:${id}`, reviewRevision: 1,
      ...(id === "mixed" ? { summary: summary(1, 2, 3) } : id === "empty" ? { summary: summary(0, 0, 0) } : { summary: null }),
    }));
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<Harness projectId="P" cards={[card("mixed"), card("empty"), card("unknown")]} />, { container });
  await vi.waitFor(() => expect(container!.querySelector('[data-card="mixed"] .board-card__requirement-summary-counts')).not.toBeNull());
  expect(requests).toEqual([["mixed", "empty", "unknown"]]);
  expect(container!.querySelector('[data-card="mixed"] .board-card__requirement-summary')!.textContent).toBe("已通过1未通过2未验证3");
  expect(container!.querySelector('[data-card="empty"] .board-card__requirement-summary')!.textContent).toBe("已通过0未通过0未验证0");
  expect(container!.querySelector('[data-card="unknown"] .board-card__requirement-summary')!.textContent).toBe("验收项摘要未知");
  expect(container!.textContent).not.toContain("全部通过");
  expect(container!.textContent).not.toContain("all passed");
});

test("不可见时不读取，重复渲染同一对象不重复请求，无关变化不刷新", async () => {
  const requests: string[][] = [];
  mockIPC(async (command, payload) => {
    if (command !== "read_ready_requirement_summaries") throw new Error(`Unexpected IPC: ${command}`);
    const { changeIds } = payload as { changeIds: string[] };
    requests.push(changeIds);
    return changeIds.map(id => ({ changeId: id, revision: 1, candidateBasis: `candidate:${id}`, reviewRevision: 1, summary: summary(1, 0, 0) }));
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const render = (cards: Card[], enabled: boolean) =>
    renderReact(<Harness projectId="P" cards={cards} enabled={enabled} />, { container: container! });
  await render([card("a"), card("b")], false);
  expect(requests).toHaveLength(0);
  await render([card("a"), card("b")], true);
  await vi.waitFor(() => expect(requests).toHaveLength(1));
  expect(requests[0]).toEqual(["a", "b"]);
  await render([card("a"), card("b")], true);
  expect(requests).toHaveLength(1);
});

test("候选更换撤下旧计数并拒收迟到结果，只刷新受影响对象", async () => {
  const requests: { ids: string[]; resolve: (value: unknown) => void }[] = [];
  mockIPC((command, payload) => {
    if (command !== "read_ready_requirement_summaries") throw new Error(`Unexpected IPC: ${command}`);
    const { changeIds } = payload as { changeIds: string[] };
    return new Promise(resolve => requests.push({ ids: changeIds, resolve }));
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const render = (cards: Card[]) => renderReact(<Harness projectId="P" cards={cards} />, { container: container! });
  await render([card("a", 1, "candidate:a1", 1), card("b", 1, "candidate:b1", 1)]);
  await vi.waitFor(() => expect(requests).toHaveLength(1));
  expect(requests[0]!.ids).toEqual(["a", "b"]);

  await render([card("a", 1, "candidate:a2", 2), card("b", 1, "candidate:b1", 1)]);
  await vi.waitFor(() => expect(requests).toHaveLength(2));
  expect(requests[1]!.ids).toEqual(["a"]);
  expect(container!.querySelector('[data-card="a"] .board-card__requirement-summary')!.textContent).toBe("正在读取验收项摘要…");

  requests[0]!.resolve([
    { changeId: "a", revision: 1, candidateBasis: "candidate:a1", reviewRevision: 1, summary: summary(9, 9, 9) },
    { changeId: "b", revision: 1, candidateBasis: "candidate:b1", reviewRevision: 1, summary: summary(0, 1, 0) },
  ]);
  await vi.waitFor(() => expect(container!.querySelector('[data-card="b"] .board-card__requirement-summary')!.textContent).toBe("已通过0未通过1未验证0"));
  await new Promise(resolve => setTimeout(resolve, 20));
  expect(container!.querySelector('[data-card="a"] .board-card__requirement-summary')!.textContent).toBe("正在读取验收项摘要…");

  requests[1]!.resolve([{ changeId: "a", revision: 1, candidateBasis: "candidate:a2", reviewRevision: 2, summary: summary(0, 0, 2) }]);
  await vi.waitFor(() => expect(container!.querySelector('[data-card="a"] .board-card__requirement-summary')!.textContent).toBe("已通过0未通过0未验证2"));
  expect(requests).toHaveLength(2);
});

test("摘要读取失败保留卡片与重试，不改变进入详情的入口", async () => {
  let calls = 0;
  const opened: string[] = [];
  mockIPC(async (command) => {
    if (command !== "read_ready_requirement_summaries") throw new Error(`Unexpected IPC: ${command}`);
    calls++;
    if (calls === 1) throw new Error("summary read failed");
    return [{ changeId: "a", revision: 1, candidateBasis: "candidate:a", reviewRevision: 1, summary: summary(2, 1, 0) }];
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<Harness projectId="P" cards={[card("a")]} onOpen={id => opened.push(id)} />, { container });
  await vi.waitFor(() => expect(container!.querySelector('[data-card="a"] .board-card__requirement-summary')!.textContent).toContain("验收项摘要读取失败"));
  const open = container!.querySelector<HTMLButtonElement>('[data-open="a"]')!;
  expect(open.disabled).toBe(false);
  await userEvent.click(open);
  expect(opened).toEqual(["a"]);
  await userEvent.click(container!.querySelector<HTMLButtonElement>(".board-card__requirement-summary-retry")!);
  await vi.waitFor(() => expect(container!.querySelector('[data-card="a"] .board-card__requirement-summary')!.textContent).toBe("已通过2未通过1未验证0"));
  expect(calls).toBe(2);
});
test("卡片移出可见集期间旧响应被拒收后，同身份重新可见会再次请求并显示摘要", async () => {
  const requests: { ids: string[]; resolve: (value: unknown) => void }[] = [];
  mockIPC((command, payload) => {
    if (command !== "read_ready_requirement_summaries") throw new Error(`Unexpected IPC: ${command}`);
    const { changeIds } = payload as { changeIds: string[] };
    return new Promise(resolve => requests.push({ ids: changeIds, resolve }));
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const render = (cards: Card[]) => renderReact(<Harness projectId="P" cards={cards} />, { container: container! });
  await render([card("a")]);
  await vi.waitFor(() => expect(requests).toHaveLength(1));
  await render([]);
  requests[0]!.resolve([{ changeId: "a", revision: 1, candidateBasis: "candidate:a", reviewRevision: 1, summary: summary(9, 9, 9) }]);
  await new Promise(resolve => setTimeout(resolve, 20));
  expect(container!.querySelector('[data-card="a"]')).toBeNull();
  await render([card("a")]);
  await vi.waitFor(() => expect(requests).toHaveLength(2));
  expect(requests[1]!.ids).toEqual(["a"]);
  requests[1]!.resolve([{ changeId: "a", revision: 1, candidateBasis: "candidate:a", reviewRevision: 1, summary: summary(1, 2, 3) }]);
  await vi.waitFor(() => expect(container!.querySelector('[data-card="a"] .board-card__requirement-summary')!.textContent).toBe("已通过1未通过2未验证3"));
});

test("卡片移出可见集期间读取失败后，同身份重新可见会重新请求而不停在加载态", async () => {
  const requests: { ids: string[]; resolve: (value: unknown) => void; reject: (error: unknown) => void }[] = [];
  mockIPC((command, payload) => {
    if (command !== "read_ready_requirement_summaries") throw new Error(`Unexpected IPC: ${command}`);
    const { changeIds } = payload as { changeIds: string[] };
    return new Promise((resolve, reject) => requests.push({ ids: changeIds, resolve, reject }));
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const render = (cards: Card[]) => renderReact(<Harness projectId="P" cards={cards} />, { container: container! });
  await render([card("a")]);
  await vi.waitFor(() => expect(requests).toHaveLength(1));
  await render([]);
  requests[0]!.reject(new Error("late failure"));
  await new Promise(resolve => setTimeout(resolve, 20));
  await render([card("a")]);
  await vi.waitFor(() => expect(requests).toHaveLength(2));
  expect(container!.querySelector('[data-card="a"] .board-card__requirement-summary')!.textContent).toBe("正在读取验收项摘要…");
  requests[1]!.resolve([{ changeId: "a", revision: 1, candidateBasis: "candidate:a", reviewRevision: 1, summary: summary(2, 0, 1) }]);
  await vi.waitFor(() => expect(container!.querySelector('[data-card="a"] .board-card__requirement-summary')!.textContent).toBe("已通过2未通过0未验证1"));
});
