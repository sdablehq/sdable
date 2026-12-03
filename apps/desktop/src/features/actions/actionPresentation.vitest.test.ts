import { beforeEach, expect, test, vi } from "vitest";
import { createProjectStore } from "../../state/project/projectStore";
import type { ActionExecution } from "../../types/action";
import { beginActionRequest, clearActionPresentation, closeAction, markActionResultKnown, markActionUnknown, readActionRequest, presentActionMaterialChange, settleActionRequest, actionReadbacksFor, observeActionSignal, reopenUnknownActionRequest } from "./actionPresentation";

const host = vi.hoisted(() => ({ list: vi.fn() }));
vi.mock("../../lib/desktop", () => ({ listActionExecutions: host.list }));
const action: ActionExecution = { id: "execution", sourceCommandId: "command", projectId: "p", changeId: "c",
  domain: "change", actor: { kind: "human" }, kind: "approveAndRun", title: "start", presentation: "dialog",
  status: "completed", startedAtMs: 1, updatedAtMs: 2, deadlineAtMs: 3, resultSourceTurnId: null,
  steps: [], outputs: [], recoverable: false, revision: 1 };
beforeEach(() => { vi.resetAllMocks(); });

test("未知结果保留原请求，精确回读后结算并发布原执行", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  try {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "command" });
    markActionUnknown("p", "command");
    host.list.mockResolvedValueOnce([]).mockResolvedValueOnce([action]);
    await readActionRequest("p", "command");
    expect(scope.hasChangeDemand("c")).toBe(false);
    expect(scope.canRelease()).toBe(false);
    await readActionRequest("p", "command");
    expect(host.list).toHaveBeenLastCalledWith("p", { kind: "command", commandId: "command" });
    expect(scope.hasChangeDemand("c")).toBe(false);
    expect(scope.store.getState().facts.executions.map(item => item.id)).toContain("execution");
  } finally { clearActionPresentation(); vi.advanceTimersByTime(30 * 60 * 1000); vi.useRealTimers(); }
});

test("再次触发未确认操作时只回到同一对象和原请求", async () => {
  const scope = createProjectStore("p");
  try {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "command", operation: "approveAndRun" });
    markActionUnknown("p", "command");
    closeAction("p", "command");
    expect(reopenUnknownActionRequest("other", "c", "approveAndRun")).toBe(false);
    expect(reopenUnknownActionRequest("p", "other", "approveAndRun")).toBe(false);
    expect(reopenUnknownActionRequest("p", "c", "rework")).toBe(false);
    expect(reopenUnknownActionRequest("p", "c", "approveAndRun")).toBe(true);
    expect(host.list).not.toHaveBeenCalled();
    host.list.mockResolvedValueOnce([action]);
    await readActionRequest("p", "command");
    expect(host.list).toHaveBeenCalledWith("p", { kind: "command", commandId: "command" });
    expect(reopenUnknownActionRequest("p", "c", "approveAndRun")).toBe(false);
  } finally { settleActionRequest("p", "command"); clearActionPresentation(); }
});

test("启动恢复只接受原执行的更新，旧失败不能结算未知结果", async () => {
  const scope = createProjectStore("p");
  const previous = { ...action, status: "failed" as const, revision: 3 };
  const updated = { ...action, revision: 4 };
  try {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "command", operation: "resume",
      previousExecution: { id: previous.id, revision: previous.revision } });
    markActionUnknown("p", "command");
    observeActionSignal("p", previous);
    expect(host.list).not.toHaveBeenCalled();
    host.list.mockResolvedValueOnce([previous]);
    await readActionRequest("p", "command");
    expect(reopenUnknownActionRequest("p", "c", "resume")).toBe(true);
    expect(scope.store.getState().facts.executions).toEqual([]);
    observeActionSignal("p", updated);
    expect(host.list).toHaveBeenCalledTimes(1);
    expect(reopenUnknownActionRequest("p", "c", "resume")).toBe(false);
    expect(scope.store.getState().facts.executions).toEqual([updated]);
  } finally { settleActionRequest("p", "command"); clearActionPresentation(); }
});

test("错误范围结果不能结算；关闭后迟到结果仍在原范围接收并释放", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  let finish!: (result: ActionExecution[]) => void;
  try {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "command" });
    markActionUnknown("p", "command");
    host.list.mockResolvedValueOnce([{ ...action, projectId: "other" }]);
    await expect(readActionRequest("p", "command")).rejects.toThrow("different request scope");
    expect(scope.hasChangeDemand("c")).toBe(false);
    expect(scope.canRelease()).toBe(false);
    host.list.mockImplementationOnce(() => new Promise<ActionExecution[]>(resolve => { finish = resolve; }));
    const read = readActionRequest("p", "command");
    closeAction("other", "command");
    closeAction("p", "command");
    finish([action]);
    await read;
    expect(scope.hasChangeDemand("c")).toBe(false);
    vi.advanceTimersByTime(30 * 60 * 1000);
    expect(scope.canRelease()).toBe(true);
  } finally { clearActionPresentation(); vi.useRealTimers(); }
});

test("相同命令字符串在两个项目独立结算", async () => {
  vi.useFakeTimers();
  const a = createProjectStore("p"), b = createProjectStore("q");
  try {
    beginActionRequest(a, { projectId: "p", changeId: "c", commandId: "command" });
    markActionUnknown("p", "command");
    beginActionRequest(b, { projectId: "q", changeId: "c", commandId: "command" });
    markActionUnknown("q", "command");
    host.list.mockResolvedValueOnce([action]);
    await readActionRequest("p", "command");
    expect(a.hasChangeDemand("c")).toBe(false);
    expect(b.hasChangeDemand("c")).toBe(false);
    expect(b.canRelease()).toBe(false);
    host.list.mockResolvedValueOnce([{ ...action, projectId: "q" }]);
    await readActionRequest("q", "command");
    expect(b.hasChangeDemand("c")).toBe(false);
  } finally { clearActionPresentation(); vi.advanceTimersByTime(30 * 60 * 1000); vi.useRealTimers(); }
});

test("命令已返回但观察失败或为空时保留回读身份", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  try {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "command" });
    markActionResultKnown("p", "command");
    expect(scope.hasChangeDemand("c")).toBe(false);
    host.list.mockRejectedValueOnce(new Error("read failed")).mockResolvedValueOnce([]).mockResolvedValueOnce([action]);
    await expect(readActionRequest("p", "command")).rejects.toThrow("read failed");
    closeAction("p", "command");
    await readActionRequest("p", "command");
    expect(scope.canRelease()).toBe(false);
    await readActionRequest("p", "command");
    expect(host.list).toHaveBeenLastCalledWith("p", { kind: "command", commandId: "command" });
    expect(actionReadbacksFor("c")).toEqual([]);
    expect(scope.canRelease()).toBe(true);
  } finally { clearActionPresentation(); vi.advanceTimersByTime(30 * 60 * 1000); vi.useRealTimers(); }
});

test("先收到操作记录时仍保留原命令请求直到响应结算", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  try {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "command" });
    host.list.mockResolvedValueOnce([action]);
    await readActionRequest("p", "command");
    expect(scope.hasChangeDemand("c")).toBe(false);
    expect(scope.canRelease()).toBe(false);
    markActionResultKnown("p", "command");
    expect(scope.hasChangeDemand("c")).toBe(false);
    expect(host.list).toHaveBeenCalledTimes(1);
  } finally { clearActionPresentation(); vi.advanceTimersByTime(30 * 60 * 1000); vi.useRealTimers(); }
});

test("绑定 Change 的回读区分结果未知、记录待读取与读取失败", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  try {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "unknown", operation: "rework" });
    markActionUnknown("p", "unknown");
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "pending", operation: "resume" });
    markActionResultKnown("p", "pending");
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "failed", operation: "approveAndRun" });
    markActionResultKnown("p", "failed");
    host.list.mockRejectedValueOnce(new Error("read failed"));
    await expect(readActionRequest("p", "failed")).rejects.toThrow("read failed");
    const states = Object.fromEntries(actionReadbacksFor("c").map(item => [item.value.commandId, item.state]));
    expect(states).toEqual({ unknown: "unknown", pending: "readPending", failed: "readFailed" });
    expect(actionReadbacksFor("c").find(item => item.value.commandId === "unknown")?.value.operation).toBe("rework");
    expect(actionReadbacksFor("other")).toEqual([]);
  } finally {
    for (const commandId of ["unknown", "pending", "failed"]) settleActionRequest("p", commandId);
    clearActionPresentation(); vi.advanceTimersByTime(30 * 60 * 1000); vi.useRealTimers();
  }
});

test("首次快照建立命令范围后，后续进度事件直接合并而不再回读", async () => {
  vi.useFakeTimers();
  const scope = createProjectStore("p");
  try {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "command" });
    host.list.mockResolvedValueOnce([{ ...action, status: "active", revision: 2 }]);
    await readActionRequest("p", "command");
    expect(host.list).toHaveBeenCalledTimes(1);
    observeActionSignal("p", { ...action, status: "completed", revision: 3 });
    expect(host.list).toHaveBeenCalledTimes(1);
    expect(scope.store.getState().facts.executions.find(item => item.id === "execution")?.revision).toBe(3);
  } finally { clearActionPresentation(); vi.advanceTimersByTime(30 * 60 * 1000); vi.useRealTimers(); }
});

test("匹配的首条提交事件直接提供结果，命令返回后零回读", async () => {
  const scope = createProjectStore("p");
  const result = { ...action, sourceCommandId: "new-command" };
  try {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "new-command" });
    observeActionSignal("p", { ...result, changeId: "other" });
    expect(scope.store.getState().facts.executions).toEqual([]);
    observeActionSignal("p", result);
    observeActionSignal("p", { ...result, id: "different-execution", revision: 2 });
    expect(scope.store.getState().facts.executions).toEqual([result]);
    markActionResultKnown("p", "new-command");
    await readActionRequest("p", "new-command");
    expect(host.list).not.toHaveBeenCalled();
  } finally { settleActionRequest("p", "new-command"); clearActionPresentation(); }
});

test("命令返回时仅见进行中事件，精确回读可补齐漏掉的终态", async () => {
  const scope = createProjectStore("p");
  try {
    const result = { ...action, sourceCommandId: "missed-terminal" };
    const active = { ...result, status: "active" as const };
    const completed = { ...result, revision: 2 };
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "missed-terminal" });
    observeActionSignal("p", active);
    expect(host.list).not.toHaveBeenCalled();
    markActionResultKnown("p", "missed-terminal");
    host.list.mockRejectedValueOnce(new Error("read failed")).mockResolvedValueOnce([active]).mockResolvedValueOnce([completed]);
    await expect(readActionRequest("p", "missed-terminal")).rejects.toThrow("read failed");
    expect(actionReadbacksFor("c").find(item => item.value.commandId === "missed-terminal")?.state).toBe("readFailed");
    await readActionRequest("p", "missed-terminal");
    expect(actionReadbacksFor("c").find(item => item.value.commandId === "missed-terminal")?.state).toBe("readPending");
    await readActionRequest("p", "missed-terminal");
    observeActionSignal("p", active);
    expect(host.list.mock.calls).toEqual(Array.from({ length: 3 }, () => ["p", { kind: "command", commandId: "missed-terminal" }]));
    expect(scope.store.getState().facts.executions).toEqual([completed]);
  } finally { settleActionRequest("p", "missed-terminal"); clearActionPresentation(); }
});

test("an active event cannot hide the exact readback of a material-change result", async () => {
  const scope = createProjectStore("git-readback-project");
  const active: ActionExecution = { ...action, projectId: "git-readback-project", sourceCommandId: "git-readback-command", status: "active", revision: 1 };
  const stopped: ActionExecution = { ...action, projectId: "git-readback-project", sourceCommandId: "git-readback-command", status: "cancelled", revision: 2,
    resultSummary: { status: "continue", reason: "basisChanged", detail: "worktree moved" } };
  try {
    beginActionRequest(scope, { projectId: "git-readback-project", changeId: "c", commandId: "git-readback-command", operation: "approveAndRun" });
    observeActionSignal("git-readback-project", active);
    host.list.mockResolvedValueOnce([active]).mockResolvedValueOnce([stopped]);
    await presentActionMaterialChange("git-readback-project", "git-readback-command", { kind: "gitMaterialChanged" });
    expect(host.list).toHaveBeenCalledExactlyOnceWith("git-readback-project", { kind: "command", commandId: "git-readback-command" });
    await readActionRequest("git-readback-project", "git-readback-command");
    expect(scope.store.getState().facts.executions).toContainEqual(stopped);
  } finally { settleActionRequest("git-readback-project", "git-readback-command"); clearActionPresentation(); }
});
