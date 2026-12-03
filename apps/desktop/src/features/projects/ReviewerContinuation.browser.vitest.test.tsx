import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { ipcArguments, stringArgument } from "../../../../../quality/fixtures/tauri/browser-ipc";
import { ReviewerContinuation } from "./ReviewerContinuation";

 let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; clearMocks(); });

test("接续使用原会话，失败和切换保留草稿，成功不清除较新输入", async () => {
  const projectId = `review-test:${crypto.randomUUID()}`;
  const workspace = createWorkspaceStore();
  const session = (id: string) => agentSessionFixture({ id, projectId, adapter: "codex", status: "connected", model: "bound-model" });
  let rejectSend: (() => void) | undefined;
  let resolveSend: (() => void) | undefined;
  let calls = 0;
  mockIPC(async (command, args) => {
    if (command === "get_evidence_review") return { codebase: null, continuation: { canContinue: true, reason: null, active: false, stopRequested: false } };
    if (command === "send_agent_message") {
      const input = ipcArguments(args);
      calls++; expect(input.sessionId).toBe("one"); expect(input.model).toBe("bound-model"); expect(input.images).toEqual([]); expect(input.messageSource).toBe("composer");
      return new Promise(resolve => { resolveSend = () => resolve({}); rejectSend = () => resolve({ code: 40001, message: "拒绝接续", data: null }); });
    }
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const render = async (id: string) => (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ReviewerContinuation key={id} session={session(id)} changeId="change" revision="1" locale="zh-CN" t={locales["zh-CN"]} onRefresh={() => {}} /></WorkspaceStoreContext.Provider>, { container: host! }));
  await render("one");
  const field = () => document.querySelector<HTMLTextAreaElement>('textarea')!;
  await vi.waitFor(() => expect(field()).toBeTruthy());
  await userEvent.type(field(), "线索");
  await userEvent.click(document.querySelector<HTMLButtonElement>('button[type=submit]')!);
  await vi.waitFor(() => expect(calls).toBe(1));
  await render("two"); await vi.waitFor(() => expect(field()).toBeTruthy()); expect(field().value).toBe("");
  rejectSend!();
  await vi.waitFor(() => expect(workspace.read(projectId).reviewerInputs.one?.pending).toBe(false));
  await render("one"); await vi.waitFor(() => expect(field()?.value).toBe("线索"));
  await userEvent.click(document.querySelector<HTMLButtonElement>('button[type=submit]')!);
  await vi.waitFor(() => expect(calls).toBe(2));
  await userEvent.type(field(), "更新"); const updated = field().value; resolveSend!();
  await vi.waitFor(() => expect(workspace.read(projectId).reviewerInputs.one?.pending).toBe(false));
  expect(field().value).toBe(updated);
});

test("未知执行只经恢复入口核对收束，失败可原位重试且不派发", async () => {
  const projectId = `review-recovery:${crypto.randomUUID()}`;
  const workspace = createWorkspaceStore();
  const session = agentSessionFixture({ id: "review", projectId, adapter: "codex", status: "connected" });
  let state: { canContinue: boolean; reason: string | null; active: boolean; stopRequested: boolean; recoveryAvailable: boolean } = { canContinue: false, reason: "上一轮执行结果未知", active: false, stopRequested: false, recoveryAvailable: true };
  let recoveries = 0; let sends = 0;
  mockIPC(async command => {
    if (command === "get_evidence_review") return { codebase: null, continuation: state };
    if (command === "recover_evidence_review") {
      recoveries++;
      if (recoveries === 1) {
        state = { canContinue: false, reason: "原执行仍在活动，请先停止并重试", active: true, stopRequested: false, recoveryAvailable: false };
        return { code: 40001, message: "原执行仍在活动，请先停止并重试", data: null };
      }
      state = { canContinue: true, reason: null, active: false, stopRequested: false, recoveryAvailable: false };
      return { status: "settled" };
    }
    if (command === "send_agent_message") { sends++; return {}; }
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const render = async (revision: string) => (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ReviewerContinuation session={session} changeId="change" revision={revision} locale="zh-CN" t={locales["zh-CN"]} onRefresh={() => {}} /></WorkspaceStoreContext.Provider>, { container: host! }));
  await render("1");
  await vi.waitFor(() => expect(host?.textContent).toContain("恢复复核"));
  expect(host!.querySelector("textarea")).toBeNull();
  const recover = () => [...host!.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "恢复复核" || button.textContent === "重试恢复复核")!;
  await userEvent.click(recover());
  await vi.waitFor(() => expect(recover().textContent).toBe("重试恢复复核"));
  expect(host!.querySelector("textarea")).toBeNull();
  await userEvent.click(recover());
  await vi.waitFor(() => expect(host!.querySelector("textarea")).toBeTruthy());
  expect(recoveries).toBe(2); expect(sends).toBe(0);
  expect(host!.textContent).not.toContain("恢复复核");
});

test("恢复发现正式结果已保存时只展示结果，不派发也不进入接续", async () => {
  const projectId = `review-saved:${crypto.randomUUID()}`;
  const workspace = createWorkspaceStore();
  const session = agentSessionFixture({ id: "review", projectId, adapter: "codex", status: "connected" });
  let saved = false; let recoveries = 0; let sends = 0;
  mockIPC(async command => {
    if (command === "get_evidence_review") return {
      codebase: saved ? { approved: false, summary: "已保存结论", reason: "原正式结果仍然适用" } : null,
      continuation: saved
        ? { canContinue: false, reason: "该复核已有完整正式结论", active: false, stopRequested: false, recoveryAvailable: false }
        : { canContinue: false, reason: "上一轮执行结果未知", active: false, stopRequested: false, recoveryAvailable: true },
    };
    if (command === "recover_evidence_review") { recoveries++; saved = true; return { status: "resultSaved" }; }
    if (command === "send_agent_message") { sends++; return {}; }
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ReviewerContinuation session={session} changeId="change" revision="1" locale="zh-CN" t={locales["zh-CN"]} onRefresh={() => {}} /></WorkspaceStoreContext.Provider>, { container: host! }));
  await vi.waitFor(() => expect(host?.textContent).toContain("恢复复核"));
  await userEvent.click([...host!.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "恢复复核")!);
  await vi.waitFor(() => expect(host?.textContent).toMatch(/已有(?:完整)?正式结论/));
  expect(recoveries).toBe(1); expect(sends).toBe(0);
  expect(host!.querySelector("textarea")).toBeNull();
  expect([...host!.querySelectorAll("button")].some(button => button.textContent === "恢复复核")).toBe(false);
});

test("Host 不允许接续时显示原因；活动只允许停止一次", async () => {
  const projectId = `review-test:${crypto.randomUUID()}`;
  const workspace = createWorkspaceStore();
  const session = agentSessionFixture({ id: "review", projectId, adapter: "codex", status: "connected" });
  let state = { canContinue: false, reason: "材料已变化", active: false, stopRequested: false };
  let stops = 0;
  mockIPC(async command => {
    if (command === "get_evidence_review") return { codebase: null, continuation: state };
    if (command === "cancel_agent_turn") { stops++; state = { ...state, active: true, stopRequested: true }; return; }
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const render = async (revision: string) => (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ReviewerContinuation session={session} changeId="change" revision={revision} locale="zh-CN" t={locales["zh-CN"]} onRefresh={() => {}} /></WorkspaceStoreContext.Provider>, { container: host! }));
  await render("1"); await vi.waitFor(() => expect(host?.textContent).toContain("材料已变化"));
  expect(host!.querySelector("textarea")).toBeNull();
  state = { canContinue: false, reason: "正在审查", active: true, stopRequested: false }; await render("2");
  const button = await vi.waitFor(() => {
    const stop = [...host!.querySelectorAll("button")].find(item => item.textContent === locales["zh-CN"].agentStop);
    expect(stop).toBeTruthy();
    return stop!;
  });
  await userEvent.click(button); await vi.waitFor(() => expect(stops).toBe(1));
  await vi.waitFor(() => expect(host?.querySelector('[role="status"]')?.textContent).toMatch(/正在停止/));
  expect([...host!.querySelectorAll("button")].find(item => item.textContent === locales["zh-CN"].agentStop)?.disabled).toBe(true);
});

test("正式结果与发送竞争时保留草稿并按 Host 原因只读", async () => {
  const projectId = `review-test:${crypto.randomUUID()}`;
  const workspace = createWorkspaceStore();
  const session = agentSessionFixture({ id: "review", projectId, adapter: "codex", status: "connected" });
  let state: { canContinue: boolean; reason: string | null; active: boolean; stopRequested: boolean } = { canContinue: true, reason: null, active: false, stopRequested: false };
  let codebase: { approved: boolean; summary: null; reason: string } | null = null;
  mockIPC(async command => {
    if (command === "get_evidence_review") return { codebase, continuation: state };
    if (command === "send_agent_message") { codebase = { approved: false, summary: null, reason: "完整正式结论" }; state = { ...state, canContinue: false, reason: "正式结论已保存" }; return { code: 40001, message: "正式结论已保存", data: null }; }
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ReviewerContinuation session={session} changeId="change" revision="1" locale="zh-CN" t={locales["zh-CN"]} onRefresh={() => {}} /></WorkspaceStoreContext.Provider>, { container: host! }));
  const field = await vi.waitFor(() => { const result = host!.querySelector("textarea"); expect(result).toBeTruthy(); return result!; });
  await userEvent.type(field, "尚未发送"); await userEvent.click(host!.querySelector<HTMLButtonElement>('button[type=submit]')!);
  await vi.waitFor(() => expect(host?.textContent).toContain("正式结论已保存"));
  await vi.waitFor(() => expect(field.readOnly).toBe(true));
  expect(field.value).toBe("尚未发送");
  expect(host!.querySelector<HTMLButtonElement>('button[type=submit]')!.disabled).toBe(true);
});

for (const approved of [true, false]) for (const sending of [true, false]) {
  test(`正式${approved ? "通过" : "否定"}且活动中，${sending ? "发送等待" : "无发送等待"}保持只读`, async () => {
    const projectId = `review-result:${crypto.randomUUID()}`;
    const workspace = createWorkspaceStore();
    const session = agentSessionFixture({ id: "review", projectId, adapter: "codex", status: "connected" });
    let completed = false; let sends = 0; let stops = 0; let rejectSend: (() => void) | undefined;
    mockIPC(async command => {
      if (command === "get_evidence_review") return { codebase: completed ? { approved, summary: "结果", reason: "完整结论" } : null,
        continuation: completed ? { canContinue: false, reason: "正式结果已保存", active: true, stopRequested: false } : { canContinue: true, reason: null, active: false, stopRequested: false } };
      if (command === "send_agent_message") { sends++; return new Promise(resolve => { rejectSend = () => resolve({ code: 40001, message: "已完成", data: null }); }); }
      if (command === "cancel_agent_turn") { stops++; return; }
      throw new Error(`Unexpected ${command}`);
    }, { shouldMockEvents: true });
    host = document.body.appendChild(document.createElement("div"));
    const render = async (revision: string) => (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ReviewerContinuation session={session} changeId="change" revision={revision} locale="zh-CN" t={locales["zh-CN"]} onRefresh={() => {}} /></WorkspaceStoreContext.Provider>, { container: host! }));
    await render("1");
    const field = await vi.waitFor(() => { const value = host!.querySelector("textarea"); expect(value).toBeTruthy(); return value!; });
    await userEvent.type(field, "- 草稿");
    if (sending) { await userEvent.click(host!.querySelector<HTMLButtonElement>('button[type=submit]')!); await vi.waitFor(() => expect(sends).toBe(1)); }
    completed = true; await render("2");
    await vi.waitFor(() => expect(field.readOnly).toBe(true));
    expect(host!.querySelector<HTMLButtonElement>('button[type=submit]')!.disabled).toBe(true);
    expect([...host!.querySelectorAll("button")].some(button => button.textContent === locales["zh-CN"].agentStop)).toBe(false);
    field.focus(); field.setSelectionRange(field.value.length, field.value.length);
    await userEvent.keyboard("x{Enter}{Shift>}{Enter}{/Shift}{Tab}");
    expect(field.value).toBe("- 草稿"); expect(sends).toBe(sending ? 1 : 0); expect(stops).toBe(0);
    if (sending) { rejectSend!(); await vi.waitFor(() => expect(workspace.read(projectId).reviewerInputs.review?.pending).toBe(false)); expect(field.value).toBe("- 草稿"); expect(field.readOnly).toBe(true); }
  });
}

test("未知发送仅由原会话的精确 Turn 核对，不自动重发", async () => {
  const projectId = `review-test:${crypto.randomUUID()}`;
  const workspace = createWorkspaceStore();
  const session = agentSessionFixture({ id: "review", projectId, adapter: "codex", status: "connected" });
  let turnId = ""; let match = false; let sends = 0; let reads = 0;
  mockIPC(async (command, args) => {
    if (command === "get_evidence_review") return { codebase: null, continuation: { canContinue: true, reason: null, active: false, stopRequested: false } };
    if (command === "send_agent_message") { sends++; turnId = stringArgument(ipcArguments(args), "turnId"); throw new Error("transport lost"); }
    if (command === "list_agent_turns") { reads++; expect(ipcArguments(args).sessionId).toBe("review"); return [{ id: turnId, sessionId: match ? "review" : "another" }]; }
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ReviewerContinuation session={session} changeId="change" revision="1" locale="zh-CN" t={locales["zh-CN"]} onRefresh={() => {}} /></WorkspaceStoreContext.Provider>, { container: host! }));
  const field = await vi.waitFor(() => { const element = host!.querySelector("textarea"); expect(element).toBeTruthy(); return element!; });
  await userEvent.type(field, "原始线索"); await userEvent.click(host!.querySelector<HTMLButtonElement>('button[type=submit]')!);
  await vi.waitFor(() => expect(host?.textContent).toContain("发送结果未知"));
  const check = () => [...host!.querySelectorAll("button")].find(button => button.textContent === "重新读取发送结果")!;
  await userEvent.click(check()); await vi.waitFor(() => expect(reads).toBe(1));
  await vi.waitFor(() => expect(workspace.read(projectId).reviewerInputs.review?.uncertainTurn?.id).toBe(turnId));
  expect(field.value).toBe("原始线索"); expect(sends).toBe(1);
  match = true; await userEvent.click(check());
  await vi.waitFor(() => expect(workspace.read(projectId).reviewerInputs.review?.uncertainTurn).toBeNull());
  expect(field.value).toBe(""); expect(sends).toBe(1);
});

test("停止失败晚到不会显示到另一个 reviewer", async () => {
  const projectId = `review-test:${crypto.randomUUID()}`;
  const workspace = createWorkspaceStore();
  let rejectStop: (() => void) | undefined;
  mockIPC(async command => {
    if (command === "get_evidence_review") return { codebase: null, continuation: { canContinue: false, reason: "运行中", active: true, stopRequested: false } };
    if (command === "cancel_agent_turn") return new Promise((_resolve, reject) => { rejectStop = () => reject(new Error("原 reviewer 停止失败")); });
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  const render = async (id: string) => (await renderReact(<WorkspaceStoreContext.Provider value={workspace}><ReviewerContinuation key={id} session={agentSessionFixture({ id, projectId, adapter: "codex", status: "connected" })} changeId="change" revision="1" locale="zh-CN" t={locales["zh-CN"]} onRefresh={() => {}} /></WorkspaceStoreContext.Provider>, { container: host! }));
  await render("one");
  const stop = await vi.waitFor(() => { const button = [...host!.querySelectorAll("button")].find(item => item.textContent === locales["zh-CN"].agentStop); expect(button).toBeTruthy(); return button!; });
  await userEvent.click(stop); await vi.waitFor(() => expect(rejectStop).toBeDefined());
  await render("two"); rejectStop!();
  await vi.waitFor(() => expect(host?.textContent).toMatch(/仍在运行/));
  expect(host?.textContent).not.toContain("原 reviewer 停止失败");
});
