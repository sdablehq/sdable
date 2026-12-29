import { afterEach, expect, test, vi } from "vitest";
import { Activity, useState } from "react";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AgentInteractionView, RuntimeInteractionErrors } from "./AgentInteraction";
import type { InteractionDraft, InteractionReader } from "./useAgentInteractions";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import type { SessionEvent } from "../../types/session";
import "../projects/changeWorkspace.scss";
import "../../styles/_tokens.scss";


let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; });
test("运行错误面保留已处理项的独立操作错误，不展示成功历史", async () => {
  const request: AgentInteractionRequest = {requestId: "operation-failed", sessionId: "s", turnId: "t", revision: 1, processed: true, presentation: "blocker", historyText: "原决定", payload: {kind: "url", arguments: {message: "失败事项\n\n原始说明\n\n人工操作", url: "https://example.com/verify"}}};
  let failure: unknown = new Error("独立操作失败");
  const reader = {requests: [request, {...request, requestId: "success", payload: {kind: "url", arguments: {message: "成功历史\n\n说明\n\n操作", url: "https://example.com/verify"}}}], error: null, loaded: true, refresh: async () => {}, draft: () => ({}), updateDraft: vi.fn(), saved: () => undefined, failure: (id: string) => id === request.requestId ? failure : null, busy: () => false, respond: vi.fn()} as InteractionReader;
  host = document.body.appendChild(document.createElement("div"));
  const render = async () => await renderReact(<RuntimeInteractionErrors reader={reader} locale="zh-CN"/>, { container: host! });
  await render();
  expect(host.textContent).toContain("独立操作失败");
  expect(host.textContent).toContain("原始说明");
  expect(host.textContent).toContain("原决定");
  expect(host.textContent).not.toContain("成功历史");
  expect(host.querySelector(".change-runtime-attention")).toBeNull();
  failure = null; await render();
  expect(host.querySelector(".change-runtime-errors")).toBeNull();
});
test("运行页只在进入时对已有待办高亮，刷新不重播，重新进入重新判断", async () => {
  const pending: AgentInteractionRequest = {requestId: "pending", sessionId: "s", turnId: "t", revision: 1, processed: false, presentation: "blocker", payload: {kind: "url", arguments: {message: "待办\n\n说明内容\n\n执行", url: "https://example.com/verify"}}};
  let requests: AgentInteractionRequest[] = [];
  const reader = {get requests() {return requests;}, error: null, loaded: true, refresh: async () => {}, draft: () => ({}), updateDraft: vi.fn(), saved: () => undefined, failure: () => null, busy: () => false, respond: vi.fn()} as InteractionReader;
  host = document.body.appendChild(document.createElement("div"));
  let hidden = false;
  const render = async () => await renderReact(<div className="change-detail-panels"><Activity mode={hidden ? "hidden" : "visible"}><div className="stage-book__page-scroll" hidden={hidden}><AgentInteractionView reader={reader} locale="zh-CN" surface="detail" filter={item => !item.processed}/></div></Activity></div>, { container: host! });
  await render();
  expect(host.querySelector(".change-runtime-attention")).toBeNull();
  requests = [pending, {...pending, requestId: "done", processed: true, payload: {kind: "url", arguments: {message: "历史\n\n历史说明\n\n操作", url: "https://example.com/verify"}}}]; await render();
  let attention = host.querySelector<HTMLElement>(".change-runtime-attention")!;
  expect(attention.textContent).toContain("待办");
  expect(attention.textContent).not.toContain("历史");
  expect(getComputedStyle(attention).animationName).toBe("none");
  hidden = true; await render(); await vi.waitFor(() => expect(attention.hasAttribute("data-enter-highlight")).toBe(false));
  hidden = false; await render(); await vi.waitFor(() => expect(attention.hasAttribute("data-enter-highlight")).toBe(true));
  expect(getComputedStyle(attention).animationIterationCount).toBe("2");
  expect(getComputedStyle(attention).animationName).toBe("change-runtime-attention-enter");
  const animation = attention.getAnimations().find(item => item instanceof CSSAnimation && item.animationName === "change-runtime-attention-enter")!;
  animation.finish();
  requests = [{...pending, revision: 2}]; await render();
  expect(attention.getAnimations().filter(item => item instanceof CSSAnimation && item.animationName === "change-runtime-attention-enter" && item.playState === "running")).toHaveLength(0);
  requests = []; await render();
  expect(host.querySelector(".change-runtime-attention")).toBeNull();
  requests = [pending]; await render(); attention = host.querySelector<HTMLElement>(".change-runtime-attention")!;
  expect(getComputedStyle(attention).animationName).toBe("none");
});
test("普通回答通过详情读取，预分配接续不显示成功状态", async () => {
  const request: AgentInteractionRequest = { requestId: "one", sessionId: "s", turnId: "first", revision: 1, processed: true, presentation: "blocker", historyText: "答案", continuation: { commandId: "cmd", turnId: "next", error: null }, payload: { kind: "questions", arguments: { questions: [{ id: "q", header: "Q", question: "问题", options: [] }] } } };
  const reader = { requests: [request], error: null, loaded: true, refresh: async () => {}, draft: () => ({}), updateDraft: vi.fn(), saved: () => undefined, failure: () => null, busy: () => false, respond: vi.fn() } as InteractionReader;
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AgentInteractionView reader={reader} locale="zh-CN" surface="chat" sessionId="s"/>, { container: host! });
  expect(host.querySelector(".interaction-blocker-card")).toBeNull();
  expect(host.textContent).toContain("原交互位置暂不可用");
  expect(host.textContent).not.toContain("接续已受理");
  expect(host.querySelector(".assistant-message__user-bubble")?.closest("details")).not.toBeNull();
  expect(host.querySelector("details")?.open).toBe(false);
  expect(host.textContent).not.toContain("接续已启动");
});
test("未定位回答复用 Host 配对，子会话来源和未知历史均保持可读", async () => {
  const request: AgentInteractionRequest = { requestId: "q", sessionId: "child", parentSessionId: "parent", sourceTitle: "子任务标题", turnId: "first", revision: 1, processed: true, presentation: "blocker", historyText: "问题？\n答案\n续行", payload: { kind: "questions", arguments: { questions: [{ id: "q", header: "Q", question: "问题？", options: [] }] } } };
  const response: SessionEvent = { eventId: "user-input:q", sequence: 1, kind: "systemNotice", source: "sdable", content: "问题回答", parts: [{ id: "a", kind: "text", text: request.historyText!, arguments: JSON.stringify({ questionAnswers: [{ question: "问题？", answer: "答案\n续行" }] }), argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null, status: "complete", toolName: null }] };
  const reader = { requests: [request], error: null, loaded: true, refresh: async () => {}, draft: () => ({}), updateDraft: vi.fn(), saved: () => undefined, failure: () => null, busy: () => false, respond: vi.fn() } as InteractionReader;
  host = document.body.appendChild(document.createElement("div"));
  const render = async (responses?: Map<string, SessionEvent>) => await renderReact(<AgentInteractionView reader={reader} locale="zh-CN" surface="chat" sessionId="parent" subagentTitles={{child: "子任务标题"}} {...(responses ? {responseEvents: responses} : {})}/>, { container: host! });
  await render(new Map([["q", response]]));
  expect(host.querySelectorAll(".user-message-questions__pair")).toHaveLength(1);
  expect(host.textContent).toContain("子任务标题");
  expect(host.textContent).not.toContain("待处理问题");
  expect(host.querySelector("details")?.open).toBe(false);
  flushSync(() => host!.querySelector<HTMLElement>("summary")!.click());
  expect(host!.querySelector("details")?.open).toBe(true);
  await render();
  expect(host.textContent).toContain("问题？\n答案\n续行");
  expect(host.querySelector(".user-message-questions__pair")).toBeNull();
});

test("原锚点结果保留取消与失败，重试只接续且不重新处理", async () => {
  const request: AgentInteractionRequest = {requestId: "cancel", sessionId: "s", turnId: "t", revision: 1, processed: true, presentation: "blocker", historyText: "已取消", continuation: {commandId: "cmd", turnId: null, error: "派发失败"}, payload: {kind: "url", arguments: {message: "查看页面", url: "https://example.com"}}};
  const reader = {requests: [request], error: null, loaded: true, draft: () => ({}), saved: () => undefined, failure: () => null, busy: () => false, respond: vi.fn().mockResolvedValue(undefined)} as unknown as InteractionReader;
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AgentInteractionView anchoredResult reader={reader} locale="zh-CN" surface="chat" sessionId="s"/>, { container: host! });
  expect(host.textContent).toContain("已取消");
  expect(host.textContent).not.toContain("原交互位置暂不可用");
  expect(host.querySelector(".assistant-message__user-bubble")?.closest("details")).toBeNull();
  expect(host.textContent).toContain("派发失败");
  flushSync(() => [...host!.querySelectorAll("button")].find(button => button.textContent === "仅重试接续")!.click());
  expect(reader.respond).toHaveBeenCalledExactlyOnceWith(request, null);
});

for (const theme of ["light", "dark"]) test(`结果详情在${theme}主题及字号变化下复用输入表面和阅读宽度`, async () => {
  host = document.body.appendChild(document.createElement("div"));
  host.dataset.theme = theme;
  host.style.width = "600px";
  const answer = "完整答案与长内容".repeat(100);
  const request: AgentInteractionRequest = {requestId: "surface", sessionId: "s", turnId: "t", revision: 1, processed: true, presentation: "blocker", historyText: answer, payload: {kind: "questions", arguments: {questions: [{id: "q", header: "Q", question: "问题", options: []}]}}};
  const reader = {requests: [request], loaded: true, draft: () => ({}), saved: () => undefined, failure: () => null, busy: () => false} as unknown as InteractionReader;
  for (const size of [14, 22]) {
    host.style.setProperty("--chat-body-font-size", `${size}px`);
    await renderReact(<AgentInteractionView anchoredResult reader={reader} locale="zh-CN" surface="chat" sessionId="s"/>, { container: host! });
    expect(host.querySelector("details")).toBeNull();
    const surface = host.querySelector<HTMLElement>(".interaction-result-surface")!;
    const style = getComputedStyle(surface);
    expect(style.backgroundColor).not.toBe("rgba(0, 0, 0, 0)");
    expect(style.maxWidth).toBe("75%");
    expect(style.fontSize).toBe(`${size}px`);
    expect(surface.getBoundingClientRect().right).toBeLessThanOrEqual(host.getBoundingClientRect().right + 1);
    expect(surface.scrollWidth).toBeLessThanOrEqual(surface.clientWidth + 1);
    expect(surface.querySelector(".interaction-saved-result > p:last-child")?.textContent).toBe(answer);
    expect(surface.querySelector(".user-message-disclosure__mark")).toBeNull();
  }
});

test.each([
  ["modal", "chat"], ["blocker", "chat"], ["blocker", "detail"],
] as const)("%s 回答落库但尚未入队时在 %s 重载可仅重试发送", async (presentation, surface) => {
  const request: AgentInteractionRequest = {
    requestId: "saved-unsent", projectId: "p", sessionId: "s", turnId: "old", revision: 1,
    processed: true, presentation, historyText: "已保存答案",
    continuation: { commandId: "stable-send", turnId: null, error: null },
    payload: { kind: "questions", arguments: { questions: [{ id: "q", header: "Q", question: "选择？", options: [{ label: "A" }, { label: "B" }] }] } },
  };
  const respond = vi.fn(async () => {});
  const reader = { requests: [request], error: null, loaded: true, refresh: async () => {}, draft: () => ({}), updateDraft: vi.fn(), saved: () => undefined, failure: () => null, busy: () => false, respond } as InteractionReader;
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AgentInteractionView reader={reader} locale="zh-CN" surface={surface} sessionId="s"/>, { container: host! });
  expect(host.textContent).toContain("处理结果已保存");
  expect(host.textContent).not.toContain("接续已派发");
  const retry = [...host.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "重试发送")!;
  expect(retry).toBeTruthy();
  flushSync(() => retry.click());
  expect(respond).toHaveBeenCalledExactlyOnceWith(request, null);
});

test("同一请求多题完整提交，多个待办各自保留输入等待与错误", async () => {
  const questions = (id: string, items: [string, string][]): AgentInteractionRequest => ({
    requestId: id, projectId: "p", sessionId: "s", turnId: `turn-${id}`, revision: 1,
    processed: false, presentation: "blocker",
    payload: { kind: "questions", arguments: { questions: items.map(([questionId, question]) => ({
      id: questionId, header: questionId, question, options: [{ label: `${question}-选项` }],
    })) } },
  });
  const first = questions("first", [["q1", "第一题"], ["q2", "第二题"]]);
  const second = questions("second", [["q3", "另一请求"]]);
  const calls: { id: string; response: unknown }[] = [];
  let failFirst = true;
  function Harness() {
    const [drafts, setDrafts] = useState<Record<string, InteractionDraft>>({});
    const [busy, setBusy] = useState<Record<string, boolean>>({});
    const [errors, setErrors] = useState<Record<string, unknown>>({});
    const [processed, setProcessed] = useState<Record<string, boolean>>({});
    const requests = [first, second].map(item => ({ ...item, processed: Boolean(processed[item.requestId]) }));
    const reader: InteractionReader = {
      requests, error: null, loaded: true, refresh: async () => {},
      draft: id => drafts[id] ?? {},
      updateDraft: (id, patch) => setDrafts(current => ({ ...current, [id]: { ...current[id], ...patch } })),
      saved: () => undefined,
      failure: id => errors[id] ?? null,
      busy: id => Boolean(busy[id]),
      respond: async (target, response) => {
        setBusy(current => ({ ...current, [target.requestId]: true }));
        try {
          calls.push({ id: target.requestId, response });
          if (target.requestId === "first" && failFirst) { failFirst = false; throw new Error("第一条请求提交失败"); }
          setProcessed(current => ({ ...current, [target.requestId]: true }));
          setErrors(current => { const next = { ...current }; delete next[target.requestId]; return next; });
        } catch (error) {
          setErrors(current => ({ ...current, [target.requestId]: error }));
        } finally {
          setBusy(current => ({ ...current, [target.requestId]: false }));
        }
      },
    };
    return <AgentInteractionView reader={reader} locale="zh-CN" surface="detail" filter={item => !item.processed} />;
  }
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<Harness />, { container: host! });
  const section = (id: string) => host!.querySelector<HTMLElement>(`[data-interaction-id="${id}"]`)!;
  const pick = (id: string, question: string) => {
    const label = [...section(id).querySelectorAll<HTMLLabelElement>("label")].find(node => node.textContent?.includes(question))!;
    flushSync(() => label.querySelector("input")!.click());
  };
  pick("first", "第一题-选项");
  pick("first", "第二题-选项");
  pick("second", "另一请求-选项");
  expect(section("first").textContent).not.toContain("提交失败");
  const submit = (id: string) => flushSync(() =>
    [...section(id).querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "发送")!.click());
  submit("first");
  await vi.waitFor(() => expect(section("first").textContent).toContain("第一条请求提交失败"));
  expect(calls).toHaveLength(1);
  expect(calls[0]).toEqual({ id: "first", response: { cancelled: false, answers: {
    q1: { answers: ["第一题-选项"] }, q2: { answers: ["第二题-选项"] },
  } } });
  expect(section("second").textContent).not.toContain("第一条请求提交失败");
  expect(section("second").querySelector<HTMLInputElement>("input:checked")).not.toBeNull();
  submit("second");
  await vi.waitFor(() => expect(calls).toHaveLength(2));
  expect(calls[1]).toEqual({ id: "second", response: { cancelled: false, answers: { q3: { answers: ["另一请求-选项"] } } } });
});
