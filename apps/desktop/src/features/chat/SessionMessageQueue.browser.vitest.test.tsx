import { afterEach, expect, test, vi } from "vitest";
import type { CSSProperties } from "react";
import { cleanup, render } from "vitest-browser-react/pure";
import { userEvent } from "vitest/browser";
import { createProjectStore, type ProjectStore } from "../../state/project/projectStore";
import type { AgentTurn, SessionEvent } from "../../types/session";
import { SessionMessageFailure } from "./SessionMessageQueue";
import { projectQueueTranscript } from "./useQueueTranscript";
import { emptyQueueFeedback, emptyQueueRead } from "../../state/project/sessionQueue";

const projection = (turn: AgentTurn) => projectQueueTranscript(emptyQueueFeedback, emptyQueueRead.value, [event], "zh-CN", [turn]);
import "../../styles/app.scss";
import "./assistantMessage.scss";

const scope = vi.hoisted(() => ({ project: null as ProjectStore | null }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => scope.project }));
afterEach(async () => { await cleanup(); document.documentElement.removeAttribute("data-theme"); });
const event: SessionEvent = { eventId: "user:turn", kind: "userMessage", content: "用户输入", parts: [], sequence: 1 };
const turn: AgentTurn = { id: "turn", sessionId: "session", eventId: "answer", model: null,
  reasoningEffort: null, serviceTier: null, actionExecutionId: null, permissionMode: null,
  inputFingerprint: null, status: "failed", phase: "terminal", outcome: "failed",
  providerTurnId: null, startedAtMs: 0, finishedAtMs: null, error: "实际执行失败诊断", revision: 1 };

test("明确失败在单行和多行保持气泡右对齐，键盘可读原诊断", async () => {
  scope.project = createProjectStore("project");
  const { container: host, rerender } = await render(<></>);
  for (const [width, fontSize, text, theme] of [
    [760, 14, "单行消息", "light"],
    [760, 20, "多行输入\n第二行\n第三行", "dark"],
  ] as const) {
    document.documentElement.setAttribute("data-theme", theme);
    host.style.width = `${width}px`;
    await rerender(<div className="assistant-message assistant-message--user" style={{ width, "--chat-body-font-size": `${fontSize}px` } as CSSProperties}>
      <div className="assistant-message__user-bubble"><div style={{ whiteSpace: "pre-wrap" }}>{text}</div></div>
      <SessionMessageFailure error={projection(turn).errors.get("user:turn")} locale="zh-CN" />
    </div>);
    const bubble = host.querySelector<HTMLElement>(".assistant-message__user-bubble")!.getBoundingClientRect();
    const trigger = host.querySelector<HTMLElement>("summary")!;
    const icon = trigger.getBoundingClientRect();
    expect(icon.top).toBeGreaterThanOrEqual(bubble.bottom);
    expect(Math.abs(bubble.right - icon.right)).toBeLessThan(1);
    expect(bubble.right).toBeLessThanOrEqual(host.getBoundingClientRect().right + 1);
    expect(trigger.getAttribute("aria-label")).toBe("消息失败，查看详情");
    trigger.focus();
    await userEvent.keyboard("{Enter}");
    expect(trigger.parentElement!.hasAttribute("open")).toBe(true);
    const diagnostic = host.querySelector<HTMLElement>(".session-message-queue__failure-detail")!;
    expect(getComputedStyle(diagnostic).display).not.toBe("none");
    expect(diagnostic.textContent).toContain("实际执行失败诊断");
    await userEvent.keyboard("{Enter}");
  }
  expect(projection({ ...turn, status: "completed", outcome: "completed", error: null }).errors.size).toBe(0);
});
