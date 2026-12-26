import { useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC as installIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { getProjectionSignal } from "../../actions/subscriptions";
import { userEvent } from "vitest/browser";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { ReworkReviewDialog, useReworkReview } from "./ReworkReviewDialog";

const projection = vi.hoisted(() => ({
  read: vi.fn(),
}));
vi.mock("../../lib/changeOperationReads", () => ({ readReworkReviewBasis: projection.read }));
function mockIPC(respond: Parameters<typeof installIPC>[0]) {
  installIPC(respond, { shouldMockEvents: true });
}
const change = changeFixture({ id: "rework-c", projectId: "rework-p", stage: "Ready", revision: 7, candidateBasis: "basis", requirementKeys: ["req-one", "req-two"] });
const basis = (record: typeof change) => ({
  projectId: record.projectId, changeId: record.id, stage: record.stage, revision: record.revision,
  candidateBasis: record.candidateBasis, requirementKeys: record.requirementKeys,
});
function invalidate() {
  return emit("sdable-projection-invalidated", { revision: getProjectionSignal().revision + 1, domain: "change", projectId: change.projectId, resourceId: change.id });
}
const draft = { candidateBasis: "basis", revision: 7, comments: { overall: "", requirements: { "req-two": "原意见" } } };
const container = document.createElement("div");
document.body.append(container);
beforeEach(() => {
  document.body.append(container);
  mockIPC(command => { throw new Error(command); });
});
afterEach(async () => { await cleanupReact(); clearMocks(); vi.resetAllMocks(); });

function Board({ onRework }: { onRework: (value: import("../../types/change").ChangeSummary) => Promise<void> }) {
  const [scope, setScope] = useState("board");
  const [, rerender] = useState(0);
  const review = useReworkReview(scope);
  return <><p>Board remains visible</p><button onClick={() => review.open(change)}>返工</button><button onClick={() => setScope("elsewhere")}>离开</button><button onClick={() => rerender(value => value + 1)}>刷新</button>
    {review.target && <ReworkReviewDialog target={review.target} t={locales["zh-CN"]} onClose={review.close} onRework={async value => { if (review.target && review.isCurrent(review.target)) await onRework(value); }} />}
  </>;
}
const button = (label: string) => [...document.querySelectorAll("button")].find(item => item.textContent === label)!;

test("卡片原地读取 Review 并在明确确认后提交", async () => {
  projection.read.mockResolvedValue(basis(change));
  mockIPC(command => { if (command === "get_change_review") return draft; throw new Error(command); });
  const rework = vi.fn(async (_value: import("../../types/change").ChangeSummary) => {});
  (await renderReact(<Board onRework={rework} />, { container: container! }));
  await userEvent.click([...document.querySelectorAll("button")].find(button => button.textContent === "返工")!);
  await vi.waitFor(() => expect(document.querySelector("dialog[open]")).not.toBeNull());
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("原意见"));
  expect(document.querySelector("dialog")?.textContent).toContain("验收项 2");
  expect(document.body.textContent).toContain("Board remains visible");
  expect(projection.read).toHaveBeenCalledExactlyOnceWith("rework-p", "rework-c");
  const submit = () => [...document.querySelectorAll("button")].find(button => button.textContent === locales["zh-CN"].reviewSubmitRework);
  await vi.waitFor(() => expect(submit()?.disabled).toBe(false));
  await userEvent.click(submit()!);
  await vi.waitFor(() => expect(rework).toHaveBeenCalledOnce());
  expect(rework.mock.calls[0]?.[0]).toMatchObject({ projectId: "rework-p", id: "rework-c", candidateBasis: "basis" });
});

test("离开时已启动的草稿保存仍结算，但迟到结果不发返工命令", async () => {
  projection.read.mockResolvedValue(basis(change));
  let finish!: (value: typeof draft) => void;
  mockIPC(command => { if (command === "get_change_review") return draft; if (command === "save_change_review") return new Promise(resolve => { finish = resolve; }); throw new Error(command); });
  const rework = vi.fn(async (_value: import("../../types/change").ChangeSummary) => {});
  (await renderReact(<Board onRework={rework} />, { container: container! }));
  await userEvent.click([...document.querySelectorAll("button")].find(button => button.textContent === "返工")!);
  await vi.waitFor(() => expect(document.querySelector("textarea")).not.toBeNull());
  await userEvent.fill(document.querySelector("textarea")!, "修改意见");
  await userEvent.click([...document.querySelectorAll("button")].find(button => button.textContent === locales["zh-CN"].reviewSubmitRework)!);
  await vi.waitFor(() => expect(finish).toBeTypeOf("function"));
  flushSync(() => [...document.querySelectorAll("button")].find(button => button.textContent === "离开")!.click());
  finish({ ...draft, revision: 8, comments: { overall: "修改意见", requirements: { "req-two": "原意见" } } });
  await vi.waitFor(() => expect(document.querySelector("dialog[open]")).toBeNull());
  expect(rework).not.toHaveBeenCalled();
});

test("草稿保存触发的投影失效不取消本次返工提交", async () => {
  let finishBasis!: (value: ReturnType<typeof basis>) => void;
  projection.read.mockResolvedValueOnce(basis(change)).mockImplementation(() => new Promise(resolve => { finishBasis = resolve; }));
  let finish!: (value: typeof draft) => void;
  mockIPC(command => { if (command === "get_change_review") return draft; if (command === "save_change_review") return new Promise(resolve => { finish = resolve; }); throw new Error(command); });
  const rework = vi.fn(async (_value: import("../../types/change").ChangeSummary) => {});
  (await renderReact(<Board onRework={rework} />, { container: container! }));
  await userEvent.click(button("返工"));
  await vi.waitFor(() => expect(document.querySelector("textarea")).not.toBeNull());
  await userEvent.fill(document.querySelector("textarea")!, "新的返工意见");
  await userEvent.click(button(locales["zh-CN"].reviewSubmitRework));
  await vi.waitFor(() => expect(finish).toBeTypeOf("function"));
  await invalidate();
  await vi.waitFor(() => expect(finishBasis).toBeTypeOf("function"));
  expect(document.querySelector("textarea")).not.toBeNull();
  finish({ ...draft, revision: 8, comments: { overall: "新的返工意见", requirements: { "req-two": "原意见" } } });
  await vi.waitFor(() => expect(rework).toHaveBeenCalledOnce());
  finishBasis(basis({ ...change, revision: 8 }));
});

test("提交后离开 Ready 时关闭弹窗而不是显示依据已变化", async () => {
  let currentDetail = change;
  projection.read.mockImplementation(async () => basis(currentDetail));
  mockIPC(command => {
    if (command === "get_change_review") return draft;
    if (command === "save_change_review") return { ...draft, revision: 8, comments: { overall: "新的返工意见", requirements: { "req-two": "原意见" } } };
    throw new Error(command);
  });
  const rework = vi.fn(async (_value: import("../../types/change").ChangeSummary) => {});
  (await renderReact(<Board onRework={rework} />, { container: container! }));
  await userEvent.click(button("返工"));
  await vi.waitFor(() => expect(document.querySelector("textarea")).not.toBeNull());
  await userEvent.fill(document.querySelector("textarea")!, "新的返工意见");
  await userEvent.click(button(locales["zh-CN"].reviewSubmitRework));
  await vi.waitFor(() => expect(rework).toHaveBeenCalledOnce());
  currentDetail = { ...change, stage: "Running", candidateBasis: null, revision: 9 };
  await invalidate();
  await vi.waitFor(() => expect(document.querySelector("dialog[open]")).toBeNull());
  expect(document.body.textContent).not.toContain(locales["zh-CN"].reviewReworkUnavailable);
});

test("打开时依据已不匹配仍保留说明而不是静默关闭", async () => {
  const running = { ...change, stage: "Running" as const, candidateBasis: null, revision: 9 };
  projection.read.mockResolvedValue(basis(running));
  (await renderReact(<Board onRework={async () => {}} />, { container: container! }));
  await userEvent.click(button("返工"));
  await vi.waitFor(() => expect(document.body.textContent).toContain(locales["zh-CN"].reviewReworkUnavailable));
  await invalidate();
  await vi.waitFor(() => expect(document.body.textContent).toContain(locales["zh-CN"].reviewReworkUnavailable));
});

test("读取失败显示重试，未取得当前详情不提交", async () => {
  projection.read.mockRejectedValue(new Error("读取失败"));
  const rework = vi.fn(async (_value: import("../../types/change").ChangeSummary) => {});
  (await renderReact(<Board onRework={rework} />, { container: container! }));
  await userEvent.click([...document.querySelectorAll("button")].find(button => button.textContent === "返工")!);
  await vi.waitFor(() => expect(document.body.textContent).toContain("读取失败"));
  await userEvent.click([...document.querySelectorAll("button")].find(button => button.textContent === locales["zh-CN"].retry)!);
  await vi.waitFor(() => expect(projection.read).toHaveBeenCalledTimes(2));
  expect(rework).not.toHaveBeenCalled();
});
