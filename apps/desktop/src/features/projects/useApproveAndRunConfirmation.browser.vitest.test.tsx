import { cleanup, renderHook } from "vitest-browser-react/pure";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ReactElement } from "react";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { getChangeExecutionRecovery, type ChangeExecutionRecovery } from "../../lib/executionRecovery";
import { useApproveAndRunConfirmation } from "./useApproveAndRunConfirmation";
import type { ApproveAndRunBasis, ApproveAndRunRead } from "./ApproveAndRunDialog";
import { readDraftStartBasis } from "../../lib/changeOperationReads";

vi.mock("../../lib/changeOperationReads", () => ({ readDraftStartBasis: vi.fn() }));
vi.mock("../../lib/executionRecovery", () => ({ getChangeExecutionRecovery: vi.fn() }));
vi.mock("./ApproveAndRunDialog", () => ({ ApproveAndRunDialog: () => null }));

const complete = (): ChangeExecutionRecovery => ({
  change: changeFixture({ projectId: "P", id: "C", stage: "Running", revision: 8, attemptId: "A", description: "Confirmed goal",
    workspace: { id: "W", state: "active", baseRef: "main", baseHead: "a".repeat(40), revision: 3 } }),
  operation: "resume",
  recovery: { confirmationBasis: "opaque-basis", attemptId: "A", workspaceId: "W", workspaceRevision: 3,
    worktreePath: "/missing", branch: "sdable/C", commit: "a".repeat(40), source: "managedBranch",
    definitionConfirmed: true, lossExplanation: "Uncommitted files cannot be restored." },
});
async function harness() {
  const onError = vi.fn();
  const { result } = await renderHook(() => useApproveAndRunConfirmation("P", "zh-CN", onError));
  const dialog = () => result.current.confirmationDialog as ReactElement<{
    read: ApproveAndRunRead; onApprove: (basis: ApproveAndRunBasis) => void; onReturn: () => void; onRetry: () => void;
  }> | null;
  return { result, dialog };
}

beforeEach(() => { vi.resetAllMocks(); });
afterEach(cleanup);

test("完整恢复依据在同一确认弹窗交给 Human，批准后原样返回", async () => {
  vi.mocked(getChangeExecutionRecovery).mockResolvedValue(complete());
  const h = await harness();
  const waiting = h.result.current.requestRecovery(complete().change, "resume");
  await vi.waitUntil(() => h.dialog()?.props.read.status === "ready");
  const view = h.dialog();
  expect(view?.props.read).toMatchObject({ status: "ready", basis: { kind: "recovery", observation: { recovery: { confirmationBasis: "opaque-basis", commit: "a".repeat(40) } } } });
  if (view?.props.read.status !== "ready") throw new Error("Expected fresh recovery basis");
  view.props.onApprove(view.props.read.basis);
  expect(await waiting).toMatchObject({ kind: "recovery", observation: { recovery: { confirmationBasis: "opaque-basis" } } });
  expect(getChangeExecutionRecovery).toHaveBeenCalledTimes(1);
});

test("取消恢复确认不返回批准依据", async () => {
  vi.mocked(getChangeExecutionRecovery).mockResolvedValue(complete());
  const h = await harness();
  const waiting = h.result.current.requestRecovery(complete().change, "resume");
  await vi.waitUntil(() => h.dialog()?.props.read.status === "ready");
  h.dialog()?.props.onReturn();
  expect(await waiting).toBeNull();
});

test("读取失败保留原错误且明确重读；不完整材料不能批准", async () => {
  const failure = new Error("Git registry unreadable");
  vi.mocked(getChangeExecutionRecovery).mockRejectedValueOnce(failure).mockResolvedValueOnce({ ...complete(), recovery: { ...complete().recovery!, commit: "short" } });
  const h = await harness();
  const waiting = h.result.current.requestRecovery(complete().change, "resume");
  await vi.waitUntil(() => h.dialog()?.props.read.status === "failed");
  expect(h.dialog()?.props.read).toEqual({ status: "failed", error: failure });
  h.dialog()?.props.onRetry();
  await vi.waitUntil(() => h.dialog()?.props.read.status === "unavailable");
  expect(h.dialog()?.props.read.status).toBe("unavailable");
  h.dialog()?.props.onReturn();
  expect(await waiting).toBeNull();
  expect(getChangeExecutionRecovery).toHaveBeenCalledTimes(2);
});

test("恢复资格只接受恰好 40 或 64 位且非全零的完整提交身份", async () => {
  const cases = [
    { commit: "a".repeat(40), expected: "ready" },
    { commit: "A".repeat(64), expected: "ready" },
    { commit: "a".repeat(41), expected: "unavailable" },
    { commit: "a".repeat(63), expected: "unavailable" },
    { commit: "0".repeat(40), expected: "unavailable" },
    { commit: "0".repeat(64), expected: "unavailable" },
  ] as const;
  for (const item of cases) {
    vi.mocked(getChangeExecutionRecovery).mockResolvedValue({ ...complete(), recovery: { ...complete().recovery!, commit: item.commit } });
    const h = await harness();
    const waiting = h.result.current.requestRecovery(complete().change, "resume");
    await vi.waitUntil(() => h.dialog()?.props.read.status === item.expected);
    expect(h.dialog()?.props.read.status).toBe(item.expected);
    h.dialog()?.props.onReturn();
    expect(await waiting).toBeNull();
    await cleanup();
  }
});

test("健康工作区直接交回普通继续语义", async () => {
  vi.mocked(getChangeExecutionRecovery).mockResolvedValue({ ...complete(), recovery: null });
  const h = await harness();
  const decision = await h.result.current.requestRecovery(complete().change, "resume");
  expect(decision).toMatchObject({ kind: "healthy", change: { id: "C", revision: 8 } });
  expect(h.dialog()).toBeNull();
});

test("批准确认只读 Draft 启动依据并保留原 Git 依据", async () => {
  const h = await harness();
  const change = changeFixture({ projectId: "P", id: "C", stage: "Draft", revision: 3, description: "Goal", definitionFingerprint: "definition" });
  const graph = { currentCommit: "commit", refName: "branch" } as import("../../types/change").ChangeGitGraph;
  vi.mocked(readDraftStartBasis).mockResolvedValue({ change, graph });
  const waiting = h.result.current.requestApproval(change);
  await vi.waitUntil(() => h.dialog()?.props.read.status === "ready");
  const view = h.dialog();
  expect(readDraftStartBasis).toHaveBeenCalledExactlyOnceWith("P", "C", 3);
  expect(view?.props.read).toMatchObject({ status: "ready", basis: { kind: "draft", change: { id: "C" }, graph: { currentCommit: "commit" } } });
  if (view?.props.read.status !== "ready") throw new Error("Expected approval basis");
  view.props.onApprove(view.props.read.basis);
  expect(await waiting).toMatchObject({ kind: "draft", change: { revision: 3 }, graph });
});

test("缺少当前适用方案时同一资格拒绝批准并说明原因", async () => {
  const h = await harness();
  const change = changeFixture({ projectId: "P", id: "C", stage: "Draft", revision: 3, description: "Goal" });
  const graph = { currentCommit: "commit", refName: "branch" } as import("../../types/change").ChangeGitGraph;
  vi.mocked(readDraftStartBasis).mockResolvedValue({ change, graph });
  const waiting = h.result.current.requestApproval(change);
  await vi.waitUntil(() => h.dialog()?.props.read.status === "unavailable");
  expect(h.dialog()?.props.read).toEqual({ status: "unavailable", reason: "缺少或需要更新适用于本次启动的方案；保存有效方案后才能启动。" });
  h.dialog()?.props.onReturn();
  expect(await waiting).toBeNull();
});
