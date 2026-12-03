import { afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks } from "@tauri-apps/api/mocks";
import { cleanup, render } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentTurnFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { SessionEvent, SessionMessagePart } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/appearance.scss";

afterEach(async () => { await cleanup(); clearMocks(); });

const argumentsText = JSON.stringify({ command: "x".repeat(32_000), end: "ENDMARK" });

function runningToolEvent(): SessionEvent {
  return {
    eventId: "assistant:tool", sequence: 0, kind: "assistantMessage", content: "",
    parts: [{
      id: "tool:running", kind: "toolCall", text: "", toolName: "Shell",
      arguments: argumentsText, argumentsTruncated: false,
      result: null, resultTruncated: false, actionExecutionId: null, status: "running",
    }],
  };
}

test("a running modern tool keeps the composer usable and shows its value only after expansion", async () => {
  const { container } = await render(<AssistantThread {...assistantThreadFixtureProps({
    projectId: "modern-project", sessionId: "modern", composerIdentity: "modern",
    modelSelectionEnabled: true, events: [runningToolEvent()],
  })} />);
  await expect.poll(() => Boolean(container.querySelector("details.assistant-activity__item"))).toBe(true);
  const details = container.querySelector<HTMLDetailsElement>("details.assistant-activity__item")!;
  expect(details.open).toBe(false);
  expect(container.textContent).not.toContain("ENDMARK");

  const composer = container.querySelector<HTMLTextAreaElement>("textarea")!;
  expect(composer).toBeTruthy();
  await userEvent.type(composer, "输入保持可用");
  expect(composer.value).toContain("输入保持可用");

  await userEvent.click(details.querySelector("summary") as Element);
  await expect.poll(() => details.open).toBe(true);
  await expect.poll(() => container.textContent).toContain("ENDMARK");
});

test("明确工具失败后后续工具仍运行，Core未终结时不开放复制且Composer可读写", async () => {
  const event = runningToolEvent();
  event.parts = [{ ...event.parts[0]!, id: "failed", toolName: "Earlier read", status: "failed", result: "真实失败输出" },
    { ...event.parts[0]!, id: "missing", toolName: "Unsettled read", status: "incomplete", result: null },
    { ...event.parts[0]!, id: "later", toolName: "Later execution" }];
  const { container } = await render(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "activity", interactionActive: false,
    isRunning: true, turn: agentTurnFixture({ id: "core", sessionId: "activity", eventId: event.eventId, phase: "streaming", status: "running" }),
    modelSelectionEnabled: true, events: [event] })} />);
  await expect.poll(() => container.querySelector(".assistant-activity__summary[data-active=true]")?.textContent).toContain("Later execution");
  expect(container.querySelector(".assistant-message__copy")).toBeNull();
  await userEvent.click(container.querySelector("details.assistant-activity > summary")!);
  const failed = [...container.querySelectorAll<HTMLDetailsElement>(".assistant-activity__item")].find(node => node.textContent?.includes("Earlier read"))!;
  await userEvent.click(failed.querySelector("summary")!);
  expect(failed.querySelector(".error-projection")?.textContent).toContain("真实失败输出");
  expect(container.querySelector(".assistant-message__copy")).toBeNull();
  const composer = container.querySelector<HTMLTextAreaElement>("textarea")!;
  await userEvent.type(composer, "失败后仍可输入");
  expect(composer.value).toContain("失败后仍可输入");
});

test("窄窗口的副作用明细缩进显示，长命令可展开阅读全文", async () => {
  const command = "git diff --name-status -- apps/desktop/src/features/chat/AssistantActivity.tsx apps/desktop/src/features/chat/assistantMessage.scss";
  const event = runningToolEvent();
  const tool: SessionMessagePart = { ...event.parts[0]!, toolData: { kind: "execute", name: "Shell" } };
  event.parts = [
    { ...tool, id: "first", toolName: "git status", arguments: "{}", status: "complete" },
    { ...tool, toolName: command, arguments: JSON.stringify({ command }), result: "command output" },
  ];
  const thread = (parts: SessionMessagePart[]) => <div style={{ width: 360 }}>
    <AssistantThread {...assistantThreadFixtureProps({ sessionId: "command-list", events: [{ ...event, parts }] })} />
  </div>;
  const { container, rerender } = await render(thread(event.parts.slice(-1)));
  const standalone = () => container.querySelector(".assistant-activity__item--standalone > summary");
  await expect.poll(() => standalone()?.isConnected).toBe(true);
  const standaloneHeight = standalone()!.getBoundingClientRect().height;
  await rerender(thread(event.parts));
  const group = () => container.querySelector<HTMLDetailsElement>("details.assistant-activity")!;
  await expect.poll(() => Boolean(group())).toBe(true);
  const summary = group().querySelector("summary")!;
  expect(summary.getBoundingClientRect().height).toBe(standaloneHeight);
  await userEvent.click(summary);
  const list = group().querySelector(".assistant-activity__content")!;
  const rows = [...list.querySelectorAll("summary")];
  expect(rows.map(row => row.textContent)).toEqual(["git status", command]);
  const label = rows[1]!.querySelector<HTMLElement>(".assistant-activity__item-label")!;
  const icon = rows[1]!.querySelector('[data-activity-icon="command"]')!;
  expect(list.getBoundingClientRect().left).toBeGreaterThan(summary.getBoundingClientRect().left);
  expect(icon.getBoundingClientRect().left).toBeGreaterThan(list.getBoundingClientRect().left);
  expect(getComputedStyle(list).marginTop).toBe(getComputedStyle(list).marginBottom);
  expect(getComputedStyle(list).borderInlineStartWidth).toBe("1px");
  expect(label.scrollWidth).toBeGreaterThan(label.clientWidth);
  expect(getComputedStyle(label).textOverflow).toBe("ellipsis");
  expect(list.scrollWidth).toBeLessThanOrEqual(list.clientWidth);
  await userEvent.click(rows[1]!);
  await expect.poll(() => list.querySelector(".assistant-activity__item-content")?.textContent).toContain(command);
  const detailStyle = getComputedStyle(list.querySelector(".assistant-activity__item-content")!);
  expect(detailStyle.marginTop).toBe(detailStyle.marginBottom);
  expect(list.textContent).toContain("command output");
});

test.each([2, 12])("%i 段正文保留段间距，折叠命令上下留白对称", async (count) => {
  const event = runningToolEvent();
  const tool = event.parts[0]!;
  const prose = (id: string, text: string): SessionMessagePart => ({
    ...tool, id, text, kind: "text", status: "complete", toolName: null, arguments: null,
  });
  const lines = Array.from({ length: count }, (_, index) => "Paragraph " + index);
  event.parts = [prose("before", lines.join("\n\n")), tool, prose("after", "After command")];
  const { container } = await render(<AssistantThread {...assistantThreadFixtureProps({
    sessionId: "command-spacing", events: [event],
  })} />);
  const paragraphs = () => [...container.querySelectorAll(".assistant-markdown p")];
  const viewport = container.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  await expect.poll(() => {
    viewport.scrollTop = viewport.scrollHeight;
    return paragraphs().slice(-3).map(p => p.textContent);
  }).toEqual([...lines.slice(-2), "After command"]);
  const [first, before, after] = paragraphs().slice(-3);
  const summary = container.querySelector(".assistant-activity__item--standalone > summary")!.getBoundingClientRect();
  expect(before!.getBoundingClientRect().top).toBeGreaterThan(first!.getBoundingClientRect().bottom);
  expect(getComputedStyle(before!).marginBottom).toBe("0px");
  const above = summary.top - before!.closest(".assistant-markdown")!.getBoundingClientRect().bottom;
  const below = after!.closest(".assistant-markdown")!.getBoundingClientRect().top - summary.bottom;
  expect(above).toBe(below);
});
