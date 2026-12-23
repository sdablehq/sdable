import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { AgentTurn, SessionEvent, SessionMessagePart, SessionProviderTurn } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/appearance.scss";

let host: HTMLDivElement | undefined;
let copiedText: string | undefined;
afterEach(async () => {
  await cleanupReact();
  host = undefined;
  clearMocks(); vi.restoreAllMocks();
  copiedText = undefined;
  localStorage.clear();
  document.documentElement.removeAttribute("data-theme");
  document.documentElement.removeAttribute("data-reduced-motion");
  await page.viewport(1280, 720);
});
const baseTurn: AgentTurn = { id: "turn", sessionId: "session", eventId: "assistant", model: null, reasoningEffort: null,
  serviceTier: null, actionExecutionId: null, permissionMode: null, inputFingerprint: null, status: "running",
  phase: "streaming", outcome: null, providerTurnId: null, startedAtMs: 1000, finishedAtMs: null, error: null, revision: 1 };
const settledTurn = { ...baseTurn, phase: "terminal", status: "completed", outcome: "completed", finishedAtMs: 2000 } as const;

async function render(values: SessionMessagePart[], turn: AgentTurn = baseTurn, interrupted = false,
  nativeTime: boolean | SessionProviderTurn = false, locale: "zh-CN" | "en-US" = "zh-CN") {
  if (!host) {
    mockIPC(async (command, args) => {
      if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as { sessionId?: string }).sessionId ?? null });
      if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
      if (command === "get_projection_invalidation_revision") return 1;
      throw new Error(`Unexpected IPC: ${command}`);
    }, { shouldMockEvents: true });
    host = document.body.appendChild(document.createElement("div"));
  }
  const event: SessionEvent = { eventId: "assistant", sequence: 1, kind: "assistantMessage", content: "", parts: values, interrupted,
    ...(nativeTime ? { providerTurns: [nativeTime === true
      ? { providerTurnId: "native", startedAtMs: Date.now() - 5_000, completedAtMs: null, durationMs: null } : nativeTime],
      parts: values.map(part => ({ ...part, providerTurnId: "native" })) } : {}) };
  await renderReact(<AssistantThread {...assistantThreadFixtureProps({ sessionId: "session", agent: "custom:any",
    events: [event], turn, locale, isRunning: turn.phase !== "terminal" })} />, { container: host! });
}
const final = () => messagePartFixture({ id: "final", kind: "text", text: "Answer", messagePhase: "finalAnswer", status: "running" });
const commentary = (id: string, text: string, status: SessionMessagePart["status"] = "running") =>
  messagePartFixture({ id, kind: "text", text, messagePhase: "commentary", status });
const reasoning = (id: string, text: string, activityKind: "thinking" | "reasoningSummary" | null = "thinking",
  status: SessionMessagePart["status"] = "running") =>
  messagePartFixture({ id, kind: "reasoning", status, text, activityKind });
const tool = (id = "tool") => messagePartFixture({ id, kind: "toolCall", status: "complete", toolName: "Read", arguments: "{}", result: "Observed result" });
const prose = () => [...host!.querySelectorAll<HTMLElement>(".assistant-reasoning")];
const toolRow = () => host!.querySelector<HTMLElement>('.assistant-activity__item[data-kind="toolCall"]');

async function processControl() {
  return vi.waitFor(() => {
    const button = host!.querySelector<HTMLButtonElement>(".assistant-process-control");
    expect(button).not.toBeNull();
    return button!;
  });
}

test("运行中思考与工具归入同一过程行，只显示一行最新活动", async () => {
  const first = reasoning("first", "Inspect the caller path first.");
  const second = reasoning("second", "**Refining steering projection**\n\nPublic **summary** with `code`", "reasoningSummary");
  await render([first, tool(), second], baseTurn, false, true, "en-US");
  const group = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>(".assistant-activity");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(group.querySelector(".assistant-activity__summary")?.textContent).toContain("Refining steering projection");
  expect(host!.textContent).not.toContain("Inspect the caller path first.");
  expect(host!.querySelector(".assistant-reasoning")).toBeNull();
  expect(host!.textContent).not.toContain("Reasoning record");
  expect(host!.querySelector(".assistant-process-control")).toBeNull();
  expect(host!.querySelector(".assistant-turn-time__status")).toBeNull();

  await userEvent.click(group.querySelector("summary")!);
  await vi.waitFor(() => expect(prose()).toHaveLength(2));
  const nodes = prose();
  expect(nodes[0]!.textContent).toContain("Inspect the caller path first.");
  expect(nodes[1]!.textContent).toContain("Refining steering projection");
  expect(nodes[1]!.querySelector("strong")?.textContent).toBe("Refining steering projection");
  expect(nodes[1]!.querySelector("code")?.textContent).toBe("code");
  const toolNode = toolRow()!;
  expect(toolNode).not.toBeNull();
  expect(toolNode.textContent).toContain("Read");
  expect(nodes[0]!.compareDocumentPosition(toolNode) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(toolNode.compareDocumentPosition(nodes[1]!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(nodes.every(node => node.querySelector("details, summary") === null)).toBe(true);
});

test("单一推理流使用有界底部预览，活动变化后回到一行", async () => {
  const lines = Array.from({ length: 8 }, (_, index) => `line ${index + 1}`);
  const streaming = reasoning("stream", lines.join("\n"), "thinking", "running");
  await render([streaming], baseTurn, false, false, "en-US");
  const tail = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>(".assistant-activity__tail");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(tail.textContent).toContain("line 8");
  expect(getComputedStyle(tail).overflowY).toBe("auto");
  expect(tail.scrollHeight).toBeGreaterThan(tail.clientHeight);
  await vi.waitFor(() => expect(tail.scrollTop).toBeGreaterThan(0));
  expect(host!.querySelector(".assistant-activity__summary")).toBeNull();

  await render([{ ...streaming, status: "complete" }, tool()], baseTurn, false, false, "en-US");
  await vi.waitFor(() => expect(host!.querySelector(".assistant-activity__tail")).toBeNull());
  const group = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>(".assistant-activity");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(group.querySelector(".assistant-activity__summary")?.textContent).toContain("Read");
  expect(host!.querySelector(".assistant-reasoning")).toBeNull();
  await userEvent.click(group.querySelector("summary")!);
  await vi.waitFor(() => expect(prose()).toHaveLength(1));
  expect(prose()[0]!.textContent).toContain("line 1");
});

test("可见正文到达后推理过程行回到一行", async () => {
  const streaming = reasoning("stream", "line 1\nline 2\nline 3\nline 4\nline 5\nline 6", "thinking", "running");
  await render([streaming, commentary("note", "Visible note")], baseTurn, false, false, "en-US");
  await vi.waitFor(() => expect(host!.textContent).toContain("Visible note"));
  expect(host!.querySelector(".assistant-activity__tail")).toBeNull();
  const group = host!.querySelector<HTMLElement>(".assistant-activity")!;
  expect(group.querySelector(".assistant-activity__summary")).not.toBeNull();
});

test("最终答复收起活动过程但可见正文保持可见", async () => {
  await render([
    reasoning("thought", "Internal thought", "thinking", "complete"),
    tool(),
    commentary("note", "Visible note", "complete"),
    final(),
  ], settledTurn, false, false, "en-US");
  const process = await processControl();
  expect(process.getAttribute("aria-expanded")).toBe("false");
  const note = await vi.waitFor(() => {
    const node = [...host!.querySelectorAll<HTMLElement>(".assistant-markdown")]
      .find(candidate => candidate.textContent?.includes("Visible note"));
    expect(node).toBeDefined();
    return node!;
  });
  expect(note.closest("[hidden]")).toBeNull();
  expect(host!.querySelector(".assistant-activity")).toBeNull();
  await vi.waitFor(() => {
    const answer = [...host!.querySelectorAll<HTMLElement>(".assistant-markdown")]
      .find(candidate => candidate.textContent?.includes("Answer"));
    expect(answer).toBeDefined();
    expect(answer!.closest("[hidden]")).toBeNull();
  });
});

test("展开已收起的最终答复过程不连带打开其后的推理组", async () => {
  await render([
    reasoning("before", "Before", "thinking", "complete"),
    final(),
    reasoning("after", "After thought", "thinking", "complete"),
  ], settledTurn, false, false, "en-US");
  const process = await processControl();
  await userEvent.click(process);
  await vi.waitFor(() => expect(prose().some(node => node.textContent?.includes("Before"))).toBe(true));
  expect(prose().some(node => node.textContent?.includes("After thought"))).toBe(false);
  const afterGroup = [...host!.querySelectorAll<HTMLDetailsElement>("details.assistant-activity")]
    .find(node => node.textContent?.includes("After thought"));
  expect(afterGroup?.open).toBe(false);
});

test("最终答复后整轮过程折叠，一次展开按原序回看且复制只取答复正文", async () => {
  vi.spyOn(navigator.clipboard, "writeText").mockImplementation(async text => { copiedText = text; });
  await render([reasoning("first", "First thought."), tool(), reasoning("second", "Second thought.", "reasoningSummary"), final()], settledTurn, false, true);
  const process = await processControl();
  expect(process.getAttribute("aria-expanded")).toBe("false");
  expect(prose()).toHaveLength(0);
  await userEvent.click(process);
  await vi.waitFor(() => expect(prose()).toHaveLength(2));
  const nodes = prose();
  expect(nodes[0]!.textContent).toContain("First thought.");
  expect(nodes[1]!.textContent).toContain("Second thought.");
  expect(nodes[0]!.compareDocumentPosition(toolRow()!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(toolRow()!.compareDocumentPosition(nodes[1]!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  await userEvent.click(host!.querySelector<HTMLButtonElement>('[aria-label="copyLabel"]')!);
  await vi.waitFor(() => expect(copiedText).toBe("Answer"));
});

test("类别晚到、分页重放与重复更新只保留同一段原文", async () => {
  const unknown = reasoning("summary", "Published thought", null);
  await render([unknown], baseTurn, false, false, "en-US");
  await vi.waitFor(() => expect(host!.querySelectorAll(".assistant-activity")).toHaveLength(1));
  expect(host!.querySelector(".assistant-activity")?.textContent).toContain("Published thought");
  await render([{ ...unknown, activityKind: "reasoningSummary" }], baseTurn, false, false, "en-US");
  await vi.waitFor(() => expect(host!.querySelector(".assistant-activity")?.textContent).toContain("Published thought"));
  expect(host!.querySelectorAll(".assistant-activity")).toHaveLength(1);
  await render([structuredClone({ ...unknown, activityKind: "reasoningSummary" })], baseTurn, false, false, "en-US");
  await vi.waitFor(() => expect(host!.querySelectorAll(".assistant-activity")).toHaveLength(1));
  await userEvent.click(host!.querySelector(".assistant-activity > summary")!);
  await vi.waitFor(() => expect(prose()).toHaveLength(1));
  expect(prose()[0]!.textContent).toContain("Published thought");
  expect(prose()[0]!.dataset.activityKind).toBe("reasoningSummary");
});

test("raw 原文与诊断保留，仅签名或空提示不占行", async () => {
  await render([reasoning("failed", "Observed raw thought", "thinking", "failed")], baseTurn, false, false, "en-US");
  const group = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>(".assistant-activity");
    expect(node).not.toBeNull();
    return node!;
  });
  await userEvent.click(group.querySelector("summary")!);
  await vi.waitFor(() => expect(prose()).toHaveLength(1));
  expect(prose()[0]!.textContent).toContain("Observed raw thought");
  expect(prose()[0]!.dataset.status).toBe("failed");

  await render([reasoning("empty", "", "thinking", "complete")], baseTurn, false, false, "en-US");
  await vi.waitFor(() => expect(host!.querySelectorAll(".assistant-activity")).toHaveLength(0));
  expect(host!.querySelectorAll(".assistant-reasoning")).toHaveLength(0);
  expect(host!.textContent).not.toContain("Reasoning record");

  await render([reasoning("diagnostic", "", "thinking", "failed")], baseTurn, false, false, "en-US");
  const item = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>('[data-kind="reasoning"]');
    expect(node).not.toBeNull();
    return node!;
  });
  expect(item.querySelector("summary")).not.toBeNull();
});

test("仅标题摘要是当前活动时显示思考提示，后续活动或正常完成时撤下", async () => {
  document.documentElement.setAttribute("data-reduced-motion", "false");
  const title = reasoning("summary", "**Planning the caller path**", "reasoningSummary", "running");
  await render([title], baseTurn, false, false, "zh-CN");
  const label = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>(".assistant-activity__item-label");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(label.textContent).toBe("正在思考");
  expect(label.dataset.active).toBe("true");
  expect(getComputedStyle(label).backgroundImage).toContain("linear-gradient");
  expect(host!.textContent).not.toContain("Planning the caller path");
  expect(host!.querySelector(".assistant-activity__tail")).toBeNull();
  expect(host!.querySelector("details.assistant-activity")).toBeNull();
  expect(host!.querySelector(".assistant-turn-time__status")).toBeNull();

  await render([title, tool()], baseTurn, false, false, "zh-CN");
  await vi.waitFor(() => expect(host!.querySelector(".assistant-activity__item-label")?.textContent).toBe("Read"));
  expect(host!.textContent).not.toContain("Planning the caller path");
  expect(host!.textContent).not.toContain("正在思考");

  await render([title, commentary("note", "Visible note")], baseTurn, false, false, "zh-CN");
  await vi.waitFor(() => expect(host!.textContent).toContain("Visible note"));
  expect(host!.querySelector(".assistant-activity")).toBeNull();
  expect(host!.textContent).not.toContain("Planning the caller path");

  await render([{ ...title, status: "complete" }], settledTurn, false, false, "zh-CN");
  await vi.waitFor(() => expect(host!.querySelector(".assistant-activity")).toBeNull());
  expect(host!.textContent).not.toContain("Planning the caller path");
  expect(host!.querySelector(".assistant-reasoning")).toBeNull();
});

test("同一摘要补入正文后原位切换，展开只读一次；一句普通正文同样可读", async () => {
  await render([reasoning("summary", "**Refining steering projection**", "reasoningSummary", "running")],
    baseTurn, false, false, "en-US");
  await vi.waitFor(() => expect(host!.querySelector(".assistant-activity__item-label")?.textContent).toBe("Thinking"));
  expect(host!.textContent).not.toContain("Refining steering projection");

  await render([reasoning("summary", "**Refining steering projection**\n\nPublic summary body", "reasoningSummary", "running")],
    baseTurn, false, false, "en-US");
  const group = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>("details.assistant-activity");
    expect(node).not.toBeNull();
    return node!;
  });
  await vi.waitFor(() => expect(group.querySelector(".assistant-activity__tail")?.textContent).toContain("Public summary body"));
  expect(host!.textContent).not.toContain("Thinking");
  await userEvent.click(group.querySelector("summary")!);
  await vi.waitFor(() => expect(prose()).toHaveLength(1));
  expect(prose()[0]!.textContent).toContain("Public summary body");
  expect(prose()[0]!.querySelector("strong")?.textContent).toBe("Refining steering projection");

  await render([reasoning("plain", "A single plain sentence.", "reasoningSummary", "running")],
    baseTurn, false, false, "en-US");
  const plain = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>("details.assistant-activity");
    expect(node).not.toBeNull();
    return node!;
  });
  await vi.waitFor(() => expect(plain.querySelector(".assistant-activity__tail")?.textContent).toContain("A single plain sentence."));
  expect(host!.textContent).not.toContain("Thinking");
  await userEvent.click(plain.querySelector("summary")!);
  await vi.waitFor(() => expect(prose()).toHaveLength(1));
  expect(prose()[0]!.textContent).toContain("A single plain sentence.");
});

test("终态重读只保留有正文的公开摘要", async () => {
  await render([
    reasoning("title", "**Only a title**", "reasoningSummary", "complete"),
    tool(),
    reasoning("body", "**Body title**\n\nReadable body", "reasoningSummary", "complete"),
    final(),
  ], settledTurn, false, false, "en-US");
  const process = await processControl();
  await userEvent.click(process);
  await vi.waitFor(() => expect(prose()).toHaveLength(1));
  expect(prose()[0]!.textContent).toContain("Readable body");
  expect(host!.textContent).not.toContain("Only a title");
  expect(toolRow()!.textContent).toContain("Read");
  expect(prose()[0]!.compareDocumentPosition(toolRow()!) & Node.DOCUMENT_POSITION_PRECEDING).toBeTruthy();

  await render([
    reasoning("title", "**Only a title**", "reasoningSummary", "complete"),
    tool(),
    reasoning("body", "**Body title**\n\nReadable body", "reasoningSummary", "complete"),
  ], settledTurn, false, false, "en-US");
  await vi.waitFor(() => expect(host!.querySelectorAll(".assistant-activity")).toHaveLength(1));
  expect(host!.textContent).not.toContain("Only a title");
});
