import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { page, userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { InteractionMessageDetails } from "./InteractionMessageDetails";
import type { AgentContentRangeRef, SessionEvent } from "../../types/session";

afterEach(async () => { await cleanup(); clearMocks(); await page.viewport(1280, 720); });

function continuationEvent(body: string, context: string | null): SessionEvent {
  return { eventId: "user:continuation", kind: "userMessage", source: "sdable", sequence: 1,
    content: body, parts: [{ id: "user:continuation:continuation", kind: "text", text: body,
      toolName: null, arguments: context,
      argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null, status: "complete" }] };
}

test.each([true, false])("接续详情分别读取帧正文和附带回答（有上下文 %s）", async hasContext => {
  const body = "Continue from the saved results.\nInteraction: continuation";
  const answers = [{ interactionId: "earlier", result: { response: { action: "decline" } } },
    { interactionId: "continuation", result: { response: { action: "accept" } } }];
  const event = continuationEvent(body, hasContext ? JSON.stringify(answers, null, 2) : null);
  await render(<InteractionMessageDetails event={event} kind="continuation" locale="zh-CN"/>);
  page.getByRole("group", { name: "接续输入详情" }).element().focus();
  const popup = page.getByRole("tooltip", { name: "实际接续消息正文" });
  await expect.element(popup).toBeVisible();
  const [bodyNode, contextNode] = popup.element().querySelectorAll("pre");
  expect(bodyNode?.textContent).toBe(body);
  if (hasContext) {
    expect(JSON.parse(contextNode?.textContent ?? "null")).toEqual(answers);
    expect(popup.element().textContent).not.toContain("实际投递上下文不可用");
  } else {
    expect(contextNode).toBeUndefined();
    expect(popup.element().textContent).toContain("实际投递上下文不可用");
  }
});

test("接续详情从同一历史范围补全长回答", async () => {
  const answers = [{ interactionId: "long", result: "answer ".repeat(5_000) + "last line" }];
  const payload = JSON.stringify(answers, null, 2);
  const offset = 32 * 1024;
  const event = continuationEvent("Exact continuation body", payload.slice(0, offset));
  const part = event.parts[0]!;
  const range: AgentContentRangeRef = { eventId: event.eventId, partId: part.id, field: "arguments", inlineBytes: offset,
    totalBytes: payload.length, upstreamTruncated: false, historySnapshotGeneration: 3, revision: 1 };
  part.displayRanges = { arguments: range };
  mockIPC((command, args) => {
    expect(command).toBe("read_agent_content");
    expect(args).toMatchObject({ eventId: event.eventId, partId: part.id, field: "arguments", offset });
    return { ...range, sessionId: "history-session", offset, nextOffset: null, value: payload.slice(offset) };
  });
  await render(<InteractionMessageDetails event={event} kind="continuation" sessionId="history-session" locale="zh-CN"/>);
  page.getByRole("group", { name: "接续输入详情" }).element().focus();
  const popup = page.getByRole("tooltip", { name: "实际接续消息正文" });
  await vi.waitFor(() => expect(popup.element().querySelectorAll("pre")[1]?.textContent?.includes("last line")).toBe(true));
  expect(JSON.parse(popup.element().querySelectorAll("pre")[1]!.textContent!)).toEqual(answers);
});

test("接续详情可聚焦、浮于布局外、Escape 关闭且卸载不残留", async () => {
  const event: SessionEvent = { eventId: "user:continuation", kind: "userMessage", sequence: 1, content: "真实回答", parts: [] };
  const { container: host, rerender } = await render(<InteractionMessageDetails event={event} kind="continuation" locale="zh-CN"/>);
  const trigger = host.querySelector<HTMLElement>("[tabindex]")!;
  const before = host.getBoundingClientRect().height;
  trigger.focus();
  await vi.waitFor(() => expect(document.querySelector(".interaction-message-details")).not.toBeNull());
  const popup = document.querySelector<HTMLElement>(".interaction-message-details")!;
  expect(popup.textContent).toContain("真实回答");
  expect(popup.querySelector("p")?.textContent).toBe("登记的接续正文");
  expect(popup.textContent).toContain("实际投递上下文不可用");
  expect(host.contains(popup)).toBe(false);
  expect(host.getBoundingClientRect().height).toBe(before);
  expect(getComputedStyle(popup.parentElement!).position).toBe("fixed");
  await userEvent.keyboard("{Escape}");
  await vi.waitFor(() => expect(document.querySelector(".interaction-message-details")).toBeNull());
  trigger.blur(); trigger.focus();
  await vi.waitFor(() => expect(document.querySelector(".interaction-message-details")).not.toBeNull());
  await rerender(<p>另一 Session</p>);
  expect(document.querySelector(".interaction-message-details")).toBeNull();
});

test("历史长文在窄窗浮层内可滚动，移入浮层保持正文和布局", async () => {
  await page.viewport(320, 420);
  const event: SessionEvent = { eventId: "user-input:historical", kind: "systemNotice", source: "sdable", sequence: 1,
    content: `${"历史原文\n".repeat(100)}正文末行`, parts: [] };
  const { container: host } = await render(<div style={{ marginTop: 175 }}><InteractionMessageDetails event={event} kind="result" locale="zh-CN"/></div>);
  const before = host.getBoundingClientRect();
  await userEvent.hover(page.getByRole("group", { name: "原交互结果详情" }));
  const details = page.getByRole("tooltip", { name: "原交互结果正文" });
  await expect.element(details).toBeVisible();
  await userEvent.hover(details);
  const popup = details.element();
  expect(popup.textContent).toContain("此历史结果未记录原消息和 Part 的位置");
  const bounds = popup.getBoundingClientRect();
  expect(bounds.left).toBeGreaterThanOrEqual(0);
  expect(bounds.right).toBeLessThanOrEqual(innerWidth);
  expect(bounds.top).toBeGreaterThanOrEqual(0);
  expect(bounds.bottom).toBeLessThanOrEqual(innerHeight);
  expect(host.getBoundingClientRect().toJSON()).toEqual(before.toJSON());
  expect(popup.scrollHeight).toBeGreaterThan(popup.clientHeight);
  popup.scrollTop = popup.scrollHeight;
  expect(popup.scrollTop).toBeGreaterThan(0);
  await expect.element(details).toBeVisible();
});
