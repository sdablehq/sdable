import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { cleanup, render } from "vitest-browser-react/pure";
import { useState } from "react";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { useStore } from "zustand";
import { OperationStatusDialog } from "../../components/ui/OperationStatusDialog";
import { ActionExecutionDialog } from "./ActionExecutionDialog";
import { beginActionRequest, clearActionPresentation, markActionResultKnown, markActionUnknown, presentAction, readActionRequest, settleActionRequest } from "./actionPresentation";
import { BoundActionReadbacks } from "./BoundActionReadbacks";
import { UnknownActionRequests } from "./UnknownActionRequests";
import { AcceptanceSummary } from "../projects/AcceptanceSummary";
import type { AcceptDialogTarget } from "../projects/acceptancePresentation";
import { projectScopes } from "../../lib/desktop";
import type { ActionExecution } from "../../types/action";
import { locales } from "../../i18n/locales";

const action = (id: string, commandId: string, status: ActionExecution["status"]): ActionExecution => ({
  id, sourceCommandId: commandId, projectId: "p", changeId: "c", domain: "change", actor: { kind: "human" },
  kind: "approveAndRun", title: id, presentation: "dialog", status, startedAtMs: 1, updatedAtMs: 2,
  deadlineAtMs: 3, resultSourceTurnId: null, steps: [], outputs: [], recoverable: false, revision: 1,
});
let host: HTMLDivElement;
beforeEach(() => { host = document.body.appendChild(document.createElement("div")); });
afterEach(async () => { await cleanup(); clearActionPresentation(); clearMocks(); });

test("历史记录不弹窗，明确命令的快速终态可见且关闭后不重开", async () => {
  const old = action("old", "old-command", "needsInput");
  const fast = action("fast", "new-command", "completed");
  const draw = () => render(<ActionExecutionDialog projectId="p" executions={[old, fast]} locale="zh-CN" onOpenDiagnostics={() => {}} />, { container: host });
  await draw();
  expect(document.querySelector('[role="dialog"]')).toBeNull();
  flushSync(() => presentAction({ projectId: "p", changeId: "c", commandId: "new-command" }));
  expect(document.querySelector('[role="dialog"]')).not.toBeNull();
  const close = document.querySelector<HTMLButtonElement>('button[aria-label="关闭"]');
  expect(close).not.toBeNull();
  flushSync(() => close!.click());
  await draw();
  expect(document.querySelector('[role="dialog"]')).toBeNull();
});

test("受管启动和验收在收到首个进度前共用请求反馈", async () => {
  const draw = () => render(<ActionExecutionDialog projectId="p" executions={[]} locale="zh-CN" onOpenDiagnostics={() => {}} />, { container: host });
  const target = { projectId: "p", changeId: "c", commandId: "pending-managed" };
  for (const operation of ["approveAndRun", "accept"] as const) {
    presentAction({ ...target, operation });
    await draw();
    const dialog = document.querySelector('[role="dialog"]');
    expect(dialog?.getAttribute("aria-busy")).toBe("true");
    expect(dialog?.querySelector('[role="status"]')?.textContent).toBe("已发出请求，正在等待操作状态。");
  }
});

test("原启动失败缓存不会盖住正在恢复或结果未知的原请求", async () => {
  const scope = projectScopes.scope("p");
  const previous = action("same-action", "same-command", "failed");
  const draw = () => render(<ActionExecutionDialog projectId="p" executions={[previous]} locale="zh-CN" onOpenDiagnostics={() => {}} />, { container: host });
  flushSync(() => {
    beginActionRequest(scope, { projectId: "p", changeId: "c", commandId: "same-command", operation: "resume",
      previousExecution: { id: previous.id, revision: previous.revision } });
  });
  await draw();
  expect(document.querySelector('[role="dialog"] [role="status"]')?.textContent).toBe("已发出请求，正在等待操作状态。");
  flushSync(() => markActionUnknown("p", "same-command"));
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain("请求结果尚未确认");
  settleActionRequest("p", "same-command");
});

test("当前请求等待输入的展示可以关闭，后续观察不会重新打开", async () => {
  const pending = action("pending", "request", "needsInput");
  const draw = () => render(<ActionExecutionDialog projectId="p" executions={[pending]} locale="zh-CN" onOpenDiagnostics={() => {}} />, { container: host });
  await draw();
  flushSync(() => presentAction({ projectId: "p", changeId: "c", commandId: "request" }));
  const close = document.querySelector<HTMLButtonElement>('button[aria-label="关闭"]');
  expect(close).not.toBeNull();
  flushSync(() => close!.click());
  await draw();
  expect(document.querySelector('[role="dialog"]')).toBeNull();
});

test("绑定 Change 的未知请求在运行区域查看，关闭后入口仍保留", async () => {
  const scope = projectScopes.scope("p-unknown");
  const result = { ...action("exact", "command-unknown", "completed"), projectId: "p-unknown" };
  mockIPC((command, args) => {
    if (command === "list_action_executions") {
      expect(args).toMatchObject({ projectId: "p-unknown", scope: { kind: "command", commandId: "command-unknown" } });
      return [result];
    }
    throw new Error(`Unexpected command: ${command}`);
  });
  function Page() {
    const executions = useStore(scope.store, state => state.facts.executions);
    return <><ActionExecutionDialog projectId="p-unknown" executions={executions} locale="zh-CN" onOpenDiagnostics={() => {}} /><BoundActionReadbacks changeId="c" locale="zh-CN" /><UnknownActionRequests projectId="p-unknown" locale="zh-CN" /></>;
  }
  await render(<Page />, { container: host });
  flushSync(() => { beginActionRequest(scope, { projectId: "p-unknown", changeId: "c", commandId: "command-unknown", operation: "rework" }); markActionUnknown("p-unknown", "command-unknown"); });
  expect(document.body.textContent).toContain("请求结果尚未确认");
  await userEvent.click(document.querySelector<HTMLButtonElement>('button[aria-label="关闭"]')!);
  expect(document.body.textContent).toContain("返工结果尚未确认");
  expect(document.body.textContent).not.toContain("操作结果未知");
  const reopen = [...document.querySelectorAll("button")].find(button => button.textContent === "查看结果");
  expect(reopen).toBeDefined();
  await userEvent.click(reopen!);
  const read = [...document.querySelectorAll("button")].find(button => button.textContent === "读取结果");
  await userEvent.click(read!);
  await vi.waitFor(() => expect(document.body.textContent).not.toContain("请求结果尚未确认"));
  expect(document.body.textContent).not.toContain("返工结果尚未确认");
  expect(document.querySelector('[role="dialog"]')).not.toBeNull();
});

test("无 Change 归属操作仍在项目层级查看", async () => {
  const scope = projectScopes.scope("p-project");
  function Page() {
    return <><ActionExecutionDialog projectId="p-project" executions={[]} locale="zh-CN" onOpenDiagnostics={() => {}} /><UnknownActionRequests projectId="p-project" locale="zh-CN" /></>;
  }
  await render(<Page />, { container: host });
  flushSync(() => { beginActionRequest(scope, { projectId: "p-project", changeId: null, commandId: "stop-all" }); markActionUnknown("p-project", "stop-all"); });
  await userEvent.click(document.querySelector<HTMLButtonElement>('button[aria-label="关闭"]')!);
  expect(document.body.textContent).toContain("操作结果未知");
  const reopen = [...document.querySelectorAll("button")].find(button => button.textContent === "查看结果");
  expect(reopen).toBeDefined();
  settleActionRequest("p-project", "stop-all");
});

test("读取失败在运行区域单独表达，重试只重读不重发业务命令", async () => {
  const scope = projectScopes.scope("p-read-failed");
  let reads = 0;
  mockIPC(command => {
    if (command === "list_action_executions") { reads++; throw new Error("read failed"); }
    throw new Error(`Unexpected command: ${command}`);
  });
  function Page() {
    return <><ActionExecutionDialog projectId="p-read-failed" executions={[]} locale="zh-CN" onOpenDiagnostics={() => {}} /><BoundActionReadbacks changeId="c" locale="zh-CN" /></>;
  }
  await render(<Page />, { container: host });
  flushSync(() => {
    beginActionRequest(scope, { projectId: "p-read-failed", changeId: "c", commandId: "rework-failed", operation: "rework" });
    markActionResultKnown("p-read-failed", "rework-failed");
  });
  await userEvent.click(document.querySelector<HTMLButtonElement>('button[aria-label="关闭"]')!);
  expect(document.body.textContent).toContain("返工已返回，正在等待操作记录");
  await expect(readActionRequest("p-read-failed", "rework-failed")).rejects.toThrow();
  await vi.waitFor(() => expect(document.body.textContent).toContain("返工的操作记录读取失败"));
  expect(document.body.textContent).not.toContain("返工结果尚未确认");
  const view = [...document.querySelectorAll("button")].find(button => button.textContent === "查看结果");
  await userEvent.click(view!);
  expect(document.body.textContent).toContain("读取操作记录失败");
  expect(document.body.textContent).toContain("已确认的请求保持不变");
  const retry = [...document.querySelectorAll("button")].find(button => button.textContent === "重试读取");
  await userEvent.click(retry!);
  await vi.waitFor(() => expect(reads).toBe(2));
  expect(document.querySelector('[role="dialog"]')).not.toBeNull();
  settleActionRequest("p-read-failed", "rework-failed");
});

test("切换 Change 不串入旧提示，迟到结果不重开已关闭弹窗", async () => {
  const scope = projectScopes.scope("p-switch");
  const result = { ...action("late", "a-command", "completed"), projectId: "p-switch", changeId: "a" };
  mockIPC((command, args) => {
    if (command === "list_action_executions") {
      expect(args).toMatchObject({ projectId: "p-switch", scope: { kind: "command", commandId: "a-command" } });
      return [result];
    }
    throw new Error(`Unexpected command: ${command}`);
  });
  function Page() {
    const executions = useStore(scope.store, state => state.facts.executions);
    return <><ActionExecutionDialog projectId="p-switch" executions={executions} locale="zh-CN" onOpenDiagnostics={() => {}} /><BoundActionReadbacks changeId="a" locale="zh-CN" /><BoundActionReadbacks changeId="b" locale="zh-CN" /></>;
  }
  await render(<Page />, { container: host });
  flushSync(() => { beginActionRequest(scope, { projectId: "p-switch", changeId: "a", commandId: "a-command", operation: "rework" }); markActionUnknown("p-switch", "a-command"); });
  await userEvent.click(document.querySelector<HTMLButtonElement>('button[aria-label="关闭"]')!);
  expect(document.body.textContent?.split("返工结果尚未确认")).toHaveLength(2);
  await readActionRequest("p-switch", "a-command");
  await vi.waitFor(() => expect(document.body.textContent).not.toContain("返工结果尚未确认"));
  expect(document.querySelector('[role="dialog"]')).toBeNull();
});

test("验收待回读复用需求与验收摘要和同一进度详情", async () => {
  const command = { projectId: "p", changeId: "c", commandId: "accept-unknown", diagnostic: null };
  const refresh = vi.fn(async () => {});
  function Page() {
    const [inspection, setInspection] = useState<AcceptDialogTarget | null>(null);
    return <><AcceptanceSummary runtime={null} actions={[]} pending={[command]} t={locales["zh-CN"]} onViewDetails={setInspection} /><ActionExecutionDialog projectId="p" executions={[]} locale="zh-CN" onOpenDiagnostics={() => {}} pendingAcceptCommands={[command]} onRefreshAccept={refresh} inspection={inspection} onCloseInspection={() => setInspection(null)} /></>;
  }
  await render(<Page />, { container: host });
  const details = [...document.querySelectorAll("button")].find(button => button.textContent === "查看详情");
  expect(details).toBeDefined();
  await userEvent.click(details!);
  expect(document.querySelector('[role="dialog"]')).not.toBeNull();
  const read = [...document.querySelectorAll("button")].find(button => button.textContent === locales["zh-CN"].acceptReadResult);
  await userEvent.click(read!);
  expect(refresh).toHaveBeenCalledWith(command);
  await userEvent.click(document.querySelector<HTMLButtonElement>('button[aria-label="关闭"]')!);
  expect([...document.querySelectorAll("button")].some(button => button.textContent === "查看详情")).toBe(true);
  expect([...document.querySelectorAll("button")].some(button => button.textContent === "查看结果")).toBe(false);
});

test("single-stage owner progress can be reopened after closure and navigation", async () => {
  const t = locales["zh-CN"];
  const draw = (busy: boolean, active: boolean) => render(
    <OperationStatusDialog identity="same-maintenance-request" title="组件维护" busy={busy} active={active} t={t} />, { container: host });
  const dialog = () => document.querySelector('[role="dialog"]');
  const reopen = () => userEvent.click([...host.querySelectorAll("button")].find(button => button.textContent === "查看操作进度")!);
  await draw(true, true);
  expect(dialog()?.getAttribute("aria-busy")).toBe("true");
  await userEvent.click(document.querySelector<HTMLButtonElement>('button[aria-label="关闭"]')!);
  expect(dialog()).toBeNull();
  await reopen();
  expect(dialog()?.getAttribute("aria-busy")).toBe("true");
  await draw(false, false);
  expect(dialog()).toBeNull();
  await draw(false, true);
  expect(dialog()).toBeNull();
  await reopen();
  expect(dialog()?.textContent).toContain(t.integrationCheckDone);
});
