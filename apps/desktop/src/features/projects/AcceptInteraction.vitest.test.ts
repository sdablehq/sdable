import { expect, test, vi } from "vitest";
import { acceptPreflightFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import type { AcceptExecution } from "../../types/change";
import { AcceptInteractionOwner } from "./AcceptInteraction";

test("离开时撤销尚未提交的验收点击，不因迟到资格读派发命令", async () => {
  const target = { projectId: "p", id: "c", revision: 1 };
  const result = acceptPreflightFixture({ projectId: "p", changeId: "c", revision: 1, eligible: true, operation: "accept", acceptanceBasis: "basis", basisChanges: null });
  let finish!: (value: typeof result) => void;
  const query = vi.fn().mockResolvedValueOnce(result).mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  const dispatch = vi.fn(async () => {});
  const owner = new AcceptInteractionOwner(() => ({ t: locales["zh-CN"], desktop: true, projectId: "p", operations: {},
    executionFor: () => null, begin: () => true, finish: () => {}, dispatch }), () => {}, query);
  const release = owner.enter(target, false);
  await owner.refresh(target);
  const accepting = owner.accept(target);
  owner.withdrawUnsubmitted();
  finish(result);
  await accepting;
  expect(dispatch).not.toHaveBeenCalled();
  expect(owner.flow).toBeNull();
  release();
});

test("卡片资格只在点击时读取一次并返回实际阻碍，不派发验收", async () => {
  const target = { projectId: "p", id: "c", revision: 1 };
  const result = acceptPreflightFixture({ projectId: "p", changeId: "c", revision: 1, eligible: false, operation: "accept" });
  const query = vi.fn().mockResolvedValue(result);
  const dispatch = vi.fn(async () => {});
  const feedback = vi.fn();
  const owner = new AcceptInteractionOwner(() => ({ t: locales["zh-CN"], desktop: true, projectId: "p", operations: {},
    executionFor: () => null, begin: () => true, finish: () => {}, dispatch }), () => {}, query);
  expect(query).not.toHaveBeenCalled();
  await owner.acceptFromCard(target, () => true, feedback);
  expect(query).toHaveBeenCalledExactlyOnceWith("p", "c");
  expect(feedback).toHaveBeenCalledExactlyOnceWith({ kind: "accept", preflight: result });
  expect(dispatch).not.toHaveBeenCalled();
});

test("卡片离开后迟到资格不派发验收", async () => {
  const target = { projectId: "p", id: "c", revision: 1 };
  const result = acceptPreflightFixture({ projectId: "p", changeId: "c", revision: 1, eligible: true, operation: "accept", acceptanceBasis: "basis", basisChanges: null });
  let resolve!: (value: typeof result) => void;
  const pending = new Promise<typeof result>(done => { resolve = done; });
  const query = vi.fn().mockReturnValue(pending);
  const dispatch = vi.fn(async () => {});
  const feedback = vi.fn();
  const owner = new AcceptInteractionOwner(() => ({ t: locales["zh-CN"], desktop: true, projectId: "p", operations: {},
    executionFor: () => null, begin: () => true, finish: () => {}, dispatch }), () => {}, query);
  let needed = true;
  const accepting = owner.acceptFromCard(target, () => needed, feedback);
  needed = false;
  resolve(result);
  await accepting;
  expect(dispatch).not.toHaveBeenCalled();
  expect(feedback).not.toHaveBeenCalled();
});

test("卡片通过即时资格检查后直接派发同一验收依据", async () => {
  const target = { projectId: "p", id: "c", revision: 1 };
  const result = acceptPreflightFixture({ projectId: "p", changeId: "c", revision: 1, eligible: true, operation: "accept", acceptanceBasis: "basis", basisChanges: null });
  const query = vi.fn().mockResolvedValue(result);
  const dispatch = vi.fn(async () => {});
  const feedback = vi.fn();
  const owner = new AcceptInteractionOwner(() => ({ t: locales["zh-CN"], desktop: true, projectId: "p", operations: {},
    executionFor: () => null, begin: () => true, finish: () => {}, dispatch }), () => {}, query);
  await owner.acceptFromCard(target, () => true, feedback);
  expect(query).toHaveBeenCalledExactlyOnceWith("p", "c");
  expect(dispatch).toHaveBeenCalledExactlyOnceWith(target, result);
  expect(feedback).not.toHaveBeenCalled();
});

test("历史恢复只能派发与原计划相同的验收依据", async () => {
  const target = { projectId: "p", id: "c", revision: 1, recoveryBasis: "original" };
  const base = acceptPreflightFixture({ projectId: "p", changeId: "c", revision: 1, eligible: true, operation: "accept", basisChanges: null });
  const exact = { ...base, operation: "recover" as const, acceptanceBasis: "original" };
  const query = vi.fn().mockResolvedValueOnce({ ...exact, acceptanceBasis: "replacement" })
    .mockResolvedValueOnce({ ...exact, operation: "accept" })
    .mockResolvedValueOnce(exact);
  const dispatch = vi.fn(async () => {});
  const feedback = vi.fn();
  const owner = new AcceptInteractionOwner(() => ({ t: locales["zh-CN"], desktop: true, projectId: "p", operations: {},
    executionFor: () => null, begin: () => true, finish: () => {}, dispatch }), () => {}, query);
  await owner.acceptFromCard(target, () => true, feedback);
  await owner.acceptFromCard(target, () => true, feedback);
  expect(dispatch).not.toHaveBeenCalled();
  expect(feedback).toHaveBeenCalledTimes(2);
  await owner.acceptFromCard(target, () => true, feedback);
  expect(dispatch).toHaveBeenCalledExactlyOnceWith(target, exact);
});


test("验收执行只来自当前命令派发或该目标的活动执行", async () => {
  const target = { projectId: "p", id: "c", revision: 1 };
  const t = locales["zh-CN"];
  const result = acceptPreflightFixture({ projectId: "p", changeId: "c", revision: 1, eligible: true, operation: "accept", acceptanceBasis: "basis", basisChanges: null });
  let completeCheck!: (value: typeof result) => void;
  const query = () => new Promise<typeof result>(resolve => { completeCheck = resolve; });
  let completeDispatch!: () => void;
  const dispatch = vi.fn(() => new Promise<void>(resolve => { completeDispatch = resolve; }));
  let execution: AcceptExecution | null = null;
  let phase = "qualification";
  const owner = new AcceptInteractionOwner(() => ({ t, desktop: true, projectId: "p", operations: {},
    executionFor: candidate => candidate.id === target.id ? execution : null,
    observationPhaseFor: () => phase, begin: () => true, finish: () => {}, dispatch }), () => {}, query);

  const accepting = owner.acceptFromCard(target, () => true, vi.fn());
  expect(owner.isExecuting(target)).toBe(false);
  completeCheck(result);
  await vi.waitFor(() => expect(dispatch).toHaveBeenCalledOnce());
  expect(owner.isExecuting(target)).toBe(true);
  expect(owner.isExecuting({ ...target, id: "other" })).toBe(false);
  expect(owner.isExecuting({ ...target, projectId: "other" })).toBe(false);

  execution = { executionId: "execution", projectId: "p", changeId: "c", commandId: "accept",
    step: "cleanupWorktree", stopping: false, stopFailure: null };
  completeDispatch();
  await accepting;
  expect(owner.isExecuting(target)).toBe(true);

  execution = null;
  phase = "commandPending";
  expect(owner.isExecuting(target)).toBe(false);
  expect(owner.decision(target).eligible).toBe(false);
});

test("验收依据变化后等待人工确认时不显示正在执行", async () => {
  const target = { projectId: "p", id: "c", revision: 1 };
  const result = acceptPreflightFixture({ projectId: "p", changeId: "c", revision: 1, eligible: true,
    operation: "accept", acceptanceBasis: "basis", basisChanges: { currentSpecPaths: ["example/spec.md"] } });
  const dispatch = vi.fn(async () => {});
  const owner = new AcceptInteractionOwner(() => ({ t: locales["zh-CN"], desktop: true, projectId: "p", operations: {},
    executionFor: () => null, begin: () => true, finish: () => {}, dispatch }), () => {}, async () => result);
  await owner.acceptFromCard(target, () => true, vi.fn());
  expect(owner.flow?.target).toEqual(target);
  expect(owner.isExecuting(target)).toBe(false);
  expect(dispatch).not.toHaveBeenCalled();
});
