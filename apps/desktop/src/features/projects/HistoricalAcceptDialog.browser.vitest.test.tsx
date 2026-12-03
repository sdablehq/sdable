import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { HistoricalAcceptDialog } from "./HistoricalAcceptDialog";

const hostApi = vi.hoisted(() => ({ read: vi.fn() }));
vi.mock("../../lib/desktopInvoke", () => ({ invoke: hostApi.read }));
beforeEach(() => mockIPC(() => undefined, { shouldMockEvents: true }));
vi.mock("../actions/ExecutionProgress", () => ({ ExecutionProgress: ({ execution }: { execution: { id: string } }) => <p>原记录 {execution.id}</p> }));

afterEach(async () => {
  await cleanup();
  clearMocks();
  vi.resetAllMocks();
});
const observation = (id: string, changeId = "c") => ({
  actionExecution: { id, projectId: "p", changeId, sourceCommandId: `request-${id}`, kind: "acceptChange", status: "failed", startedAtMs: 1, updatedAtMs: 2, steps: [], outputs: [] },
  receipt: null, active: null, stage: "Ready", recovery: null, receiptDiagnostic: null as Error | null,
});

test("历史窗口和恢复状态共用一次精确读取，回执失败保留原记录并允许重试", async () => {
  hostApi.read.mockResolvedValueOnce({ ...observation("old"), receiptDiagnostic: new Error("receipt failed") })
    .mockResolvedValue(observation("old"));
  await render(<HistoricalAcceptDialog target={{ projectId: "p", changeId: "c", commandId: "", executionId: "old" }} locale="zh-CN" onClose={() => {}} />);
  await vi.waitFor(() => expect(document.body.textContent).toContain("原记录 old"));
  expect(hostApi.read).toHaveBeenCalledExactlyOnceWith("get_accept_operation_observation", { projectId: "p", changeId: "c", commandId: "", executionId: "old" }, { reportFailure: false });
  expect(document.body.textContent).toContain("receipt failed");
  const retry = [...document.querySelectorAll("button")].find(button => button.textContent === "重试");
  expect(retry).toBeDefined();
  await userEvent.click(retry!);
  await vi.waitFor(() => expect(hostApi.read).toHaveBeenCalledTimes(2));
  await vi.waitFor(() => expect(document.body.textContent).not.toContain("receipt failed"));
});

test("切换对象后迟到的旧读取不能覆盖新历史记录", async () => {
  let finish!: (value: ReturnType<typeof observation>) => void;
  hostApi.read.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; })).mockResolvedValueOnce(observation("new", "d"));
  const dialog = (changeId: string, executionId: string) => <HistoricalAcceptDialog target={{ projectId: "p", changeId, commandId: "", executionId }} locale="zh-CN" onClose={() => {}} />;
  const view = await render(dialog("c", "old-switch"));
  await vi.waitFor(() => expect(hostApi.read).toHaveBeenCalledTimes(1));
  const current = dialog("d", "new");
  await view.rerender(current);
  await vi.waitFor(() => expect(document.body.textContent).toContain("原记录 new"));
  finish(observation("old-switch"));
  await view.rerender(current);
  expect(document.body.textContent).toContain("原记录 new");
  expect(document.body.textContent).not.toContain("原记录 old-switch");
});
