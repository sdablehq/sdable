import { afterEach, beforeEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render } from "vitest-browser-react/pure";
import { ChatWorkspace } from "./ChatWorkspace";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { agentModelFixture, agentTurnFixture, messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { SessionEvent } from "../../types/session";
import "../../styles/app.scss";
import "../../styles/appearance.scss";
import "../projects/workRoundPresentation.scss";

beforeEach(async () => { await page.viewport(1280, 720); });
afterEach(async () => { await cleanup(); clearMocks(); await page.viewport(1280, 720); });

function mockRuntime() {
  mockIPC(async (command) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot();
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    return null;
  }, { shouldMockEvents: true });
}

const models = [
  agentModelFixture({ id: "model", name: "Model", imageInput: { accepted: true, reason: null }, supportedReasoningEfforts: ["low", "high"], defaultReasoningEffort: "low", supportedServiceTiers: ["fast"], defaultServiceTier: null }),
  agentModelFixture({ id: "plain", name: "Plain", inputModalities: ["text"], imageInput: { accepted: false, reason: "No images" }, supportedReasoningEfforts: [], supportedServiceTiers: [] }),
];

function thread(overrides: Parameters<typeof assistantThreadFixtureProps>[0] = {}) {
  const events: SessionEvent[] = overrides.events ?? [
    { eventId: "user:hello", sequence: 1, kind: "userMessage", source: "sdable", content: "请查看这件事", parts: [] },
    { eventId: "assistant:answer", sequence: 2, kind: "assistantMessage", content: "好的，已查看。", parts: [messagePartFixture({ id: "answer", kind: "text", text: "好的，已查看。", status: "complete" })] },
  ];
  return <AssistantThread {...assistantThreadFixtureProps({
    sessionId: "session", projectId: "project", composerIdentity: "composer", composerKey: "composer",
    events, initializationState: "ready", agent: "test", agentBound: true,
    agents: [{ id: "test", name: "Test Agent" }],
    models, model: "model", modelLabel: "Model", modelSelectionEnabled: true,
    permissionModes: ["requestApproval", "fullAccess"],
    onSend: async () => ({ kind: "accepted" }),
    ...overrides,
  })} />;
}

async function workspace(options: { width: number; workRound?: boolean; actions?: boolean; children: import("react").ReactNode }) {
  const host = document.body.appendChild(document.createElement("div"));
  host.style.cssText = `width:${options.width}px;height:640px;`;
  const view = await render(<ChatWorkspace embedded active scope="change" changeContext={null} title="Session" chatLabel="Discussion" backNavigation={null} viewTabs={null}
    lifecycle="established" archiveDisabled={false} archiveLabel="Archive"
    onArchive={options.actions ? () => {} : undefined} sessionViews={options.actions ? ["definition-plan"] : []}
    workRoundProgress={options.workRound ? <nav className="work-round-progress" aria-label="Work">Rounds</nav> : undefined}
    workRoundLabel="Work rounds" actionsLabel="Session actions" closeLabel="Close">
    {options.children}
  </ChatWorkspace>, { container: host });
  return { host, view };
}

test("正文与 Composer 共用居中的阅读列，并在有无侧区时保持同一阅读轴", async () => {
  mockRuntime();
  const without = await workspace({ width: 1004, children: thread() });
  await expect.poll(() => without.host.querySelector(".assistant-message")).toBeTruthy();
  const message = without.host.querySelector<HTMLElement>(".assistant-message--assistant")!;
  const userBubble = without.host.querySelector<HTMLElement>(".assistant-message__user-bubble")!;
  const composer = without.host.querySelector<HTMLElement>(".assistant-composer")!;
  const plainMessage = message.getBoundingClientRect();
  const plainComposer = composer.getBoundingClientRect();
  expect(Math.abs(plainMessage.left - plainComposer.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(plainMessage.width - plainComposer.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(plainMessage.left + plainMessage.width / 2 - 502)).toBeLessThanOrEqual(1);
  expect(Math.abs(plainMessage.width - 740)).toBeLessThanOrEqual(2);
  expect(getComputedStyle(message).textAlign).toBe("start");
  expect(getComputedStyle(without.host.querySelector<HTMLElement>(".assistant-thread__viewport")!).backgroundColor).toBe("rgb(255, 255, 255)");
  expect(getComputedStyle(userBubble).backgroundColor).not.toBe("rgba(0, 0, 0, 0)");
  expect(getComputedStyle(userBubble).backgroundColor).not.toBe("rgb(255, 255, 255)");
  without.host.remove();

  const withSides = await workspace({ width: 1004, workRound: true, actions: true, children: thread() });
  await expect.poll(() => withSides.host.querySelector(".assistant-message")).toBeTruthy();
  const sidedMessage = withSides.host.querySelector<HTMLElement>(".assistant-message--assistant")!.getBoundingClientRect();
  const sidedComposer = withSides.host.querySelector<HTMLElement>(".assistant-composer")!.getBoundingClientRect();
  expect(Math.abs(sidedMessage.left - plainMessage.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(sidedMessage.width - plainMessage.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(sidedComposer.left - plainComposer.left)).toBeLessThanOrEqual(1);
  expect(Math.abs(sidedComposer.width - plainComposer.width)).toBeLessThanOrEqual(1);
  const progress = withSides.host.querySelector<HTMLElement>(".work-round-progress")!;
  const content = withSides.host.querySelector<HTMLElement>(".chat-workspace__content")!;
  expect(progress.getBoundingClientRect().right).toBeLessThanOrEqual(content.getBoundingClientRect().left + 1);
  const actionSide = withSides.host.querySelector<HTMLElement>(".chat-workspace__side--right")!;
  expect(actionSide.getBoundingClientRect().left).toBeGreaterThanOrEqual(content.getBoundingClientRect().right - 1);
  expect(getComputedStyle(progress.parentElement!).borderInlineEndStyle).toBe("solid");
  expect(getComputedStyle(actionSide).borderInlineStartStyle).toBe("none");
  withSides.host.remove();
});

test("窄窗可收起左右侧区并从可见入口恢复，关闭归焦且未打开不占空间", async () => {
  mockRuntime();
  const surface = await workspace({ width: 390, workRound: true, actions: true, children: thread() });
  await expect.poll(() => surface.host.querySelector(".assistant-message")).toBeTruthy();
  await expect.poll(() => surface.host.querySelectorAll(".chat-workspace__side-trigger").length).toBe(2);
  const [leftTrigger, rightTrigger] = [...surface.host.querySelectorAll<HTMLButtonElement>(".chat-workspace__side-trigger")];
  expect(leftTrigger!.getAttribute("aria-expanded")).toBe("true");
  expect(rightTrigger!.getAttribute("aria-expanded")).toBe("true");
  const leftSide = surface.host.querySelector<HTMLElement>(".chat-workspace__side--left")!;
  const rightSide = surface.host.querySelector<HTMLElement>(".chat-workspace__side--right")!;
  expect(leftSide.getBoundingClientRect().width).toBeGreaterThan(0);
  expect(rightSide.getBoundingClientRect().width).toBeGreaterThan(0);
  const messageWidth = () => surface.host.querySelector<HTMLElement>(".assistant-message")!.getBoundingClientRect().width;
  const before = messageWidth();

  const collapseLeft = leftSide.querySelector<HTMLButtonElement>(".chat-workspace__side-close")!;
  collapseLeft.focus();
  await userEvent.click(collapseLeft);
  expect(leftTrigger!.getAttribute("aria-expanded")).toBe("false");
  expect(leftSide.hidden).toBe(true);
  expect(leftSide.getBoundingClientRect().height).toBe(0);
  expect(document.activeElement).toBe(leftTrigger);
  expect(messageWidth()).toBeGreaterThan(before);

  await userEvent.click(leftTrigger!);
  expect(leftTrigger!.getAttribute("aria-expanded")).toBe("true");
  expect(leftSide.hidden).toBe(false);
  expect(leftSide.contains(document.activeElement)).toBe(true);
  await userEvent.keyboard("{Escape}");
  expect(leftSide.hidden).toBe(true);
  expect(document.activeElement).toBe(leftTrigger);

  const collapseRight = rightSide.querySelector<HTMLButtonElement>(".chat-workspace__side-close")!;
  collapseRight.focus();
  await userEvent.keyboard("{Enter}");
  expect(rightTrigger!.getAttribute("aria-expanded")).toBe("false");
  expect(rightSide.hidden).toBe(true);
  expect(rightSide.getBoundingClientRect().height).toBe(0);
  expect(document.activeElement).toBe(rightTrigger);
  surface.host.remove();
});

test("Composer 常态无重复外框，左侧紧排 Agent 与附件，右侧为权限模型与发送且窄窗可换行", async () => {
  mockRuntime();
  const surface = await workspace({ width: 900, actions: false, children: thread() });
  await expect.poll(() => surface.host.querySelector(".assistant-composer")).toBeTruthy();
  const composer = surface.host.querySelector<HTMLElement>(".assistant-composer")!;
  expect(getComputedStyle(composer).borderTopWidth).toBe("0px");
  expect(getComputedStyle(composer).boxShadow).not.toBe("none");
  const leading = composer.querySelector<HTMLElement>(".assistant-composer__leading")!;
  const trailing = composer.querySelector<HTMLElement>(".assistant-composer__trailing")!;
  const agent = leading.querySelector<HTMLElement>(".agent-selection")!;
  const attach = leading.querySelector<HTMLElement>(".assistant-composer__icon-button")!;
  expect(agent).not.toBeNull();
  expect(attach).not.toBeNull();
  expect(trailing.querySelector(".agent-permission-selection")).not.toBeNull();
  expect(trailing.querySelector(".agent-model-selection")).not.toBeNull();
  expect(trailing.querySelector(".assistant-composer__send, .assistant-composer__stop")).not.toBeNull();
  expect(Math.abs(attach.getBoundingClientRect().left - agent.getBoundingClientRect().right)).toBeLessThanOrEqual(8);
  expect(leading.getBoundingClientRect().right).toBeLessThanOrEqual(trailing.getBoundingClientRect().left + 1);

  await userEvent.click(composer.querySelector<HTMLButtonElement>(".agent-model-selection__trigger")!);
  const popover = document.querySelector<HTMLElement>(".agent-model-selection__popover")!;
  expect(popover).not.toBeNull();
  expect(popover.textContent).toContain("Model");
  const triggerRect = composer.querySelector<HTMLElement>(".agent-model-selection__trigger")!.getBoundingClientRect();
  expect(popover.getBoundingClientRect().bottom).toBeLessThanOrEqual(triggerRect.top + 1);
  expect(popover.textContent).toContain("reasoningEffortLabel");
  expect(popover.textContent).toContain("speedLabel");
  const reasoningRow = [...popover.querySelectorAll<HTMLElement>(".agent-model-selection__row")]
    .find(row => row.textContent?.includes("reasoningEffortLabel"))!;
  await userEvent.hover(reasoningRow);
  await expect.poll(() => document.querySelector(".agent-model-selection__submenu")).toBeTruthy();
  const submenu = document.querySelector<HTMLElement>(".agent-model-selection__submenu")!;
  expect(submenu.getBoundingClientRect().left).toBeGreaterThanOrEqual(popover.getBoundingClientRect().right - 1);
  await userEvent.keyboard("{Escape}");
  surface.host.remove();

  const plainModel = await workspace({ width: 900, actions: false, children: thread({ model: "plain" }) });
  await expect.poll(() => plainModel.host.querySelector(".assistant-composer")).toBeTruthy();
  await userEvent.click(plainModel.host.querySelector<HTMLButtonElement>(".agent-model-selection__trigger")!);
  const plainPopover = document.querySelector<HTMLElement>(".agent-model-selection__popover")!;
  expect(plainPopover.textContent).toContain("Model");
  expect(plainPopover.textContent).not.toContain("reasoningEffortLabel");
  expect(plainPopover.textContent).not.toContain("speedLabel");
  await userEvent.keyboard("{Escape}");
  plainModel.host.remove();

  const noAgent = await workspace({ width: 900, actions: false, children: thread({ agents: [], agent: "" }) });
  await expect.poll(() => noAgent.host.querySelector(".assistant-composer")).toBeTruthy();
  const leadingNoAgent = noAgent.host.querySelector<HTMLElement>(".assistant-composer__leading")!;
  expect(leadingNoAgent.querySelector(".agent-selection")).toBeNull();
  expect(leadingNoAgent.querySelector(".assistant-composer__icon-button")).not.toBeNull();
  expect(leadingNoAgent.getBoundingClientRect().width).toBeLessThanOrEqual(40);
  noAgent.host.remove();

  const noEntries = await workspace({ width: 900, actions: false, children: thread({ agents: [], agent: "", models: [models[1]!], model: "plain" }) });
  await expect.poll(() => noEntries.host.querySelector(".assistant-composer")).toBeTruthy();
  const emptyLeading = noEntries.host.querySelector<HTMLElement>(".assistant-composer__leading")!;
  expect(emptyLeading.childElementCount).toBe(0);
  expect(getComputedStyle(emptyLeading).display).toBe("none");
  noEntries.host.remove();

  const narrow = await workspace({ width: 320, actions: false, children: thread() });
  await expect.poll(() => narrow.host.querySelector(".assistant-composer")).toBeTruthy();
  const narrowComposer = narrow.host.querySelector<HTMLElement>(".assistant-composer")!;
  const narrowToolbar = narrowComposer.querySelector<HTMLElement>(".assistant-composer__toolbar")!;
  expect(narrowComposer.scrollWidth).toBeLessThanOrEqual(narrowComposer.clientWidth + 1);
  expect(narrowToolbar.scrollWidth).toBeLessThanOrEqual(narrowToolbar.clientWidth + 1);
  const send = narrowComposer.querySelector<HTMLElement>(".assistant-composer__send")!;
  const composerRect = narrowComposer.getBoundingClientRect();
  expect(send.getBoundingClientRect().right).toBeLessThanOrEqual(composerRect.right + 1);
  expect(send.getBoundingClientRect().left).toBeGreaterThanOrEqual(composerRect.left - 1);
  expect(send.checkVisibility()).toBe(true);
  expect(narrowComposer.querySelectorAll(".assistant-composer__send, .assistant-composer__stop")).toHaveLength(1);
  narrow.host.remove();
});

test("已定位的消息材料与事件能力先于本轮末端复制操作，异步补读保持顺序", async () => {
  mockRuntime();
  const turn = agentTurnFixture({ id: "turn", sessionId: "session", eventId: "assistant:answer", phase: "terminal", status: "completed", startedAtMs: 1_000, finishedAtMs: 2_000 });
  const events: SessionEvent[] = [
    { eventId: "user:hello", sequence: 1, kind: "userMessage", source: "sdable", content: "请查看", parts: [] },
    { eventId: "assistant:answer", sequence: 2, kind: "assistantMessage", content: "回答", parts: [messagePartFixture({ id: "answer", kind: "text", text: "回答", status: "complete" })] },
  ];
  const firstInsertion = { id: "plan:first", anchor: { assistantEventId: "assistant:answer", afterPartId: "answer", isolateProcess: true }, content: <span data-material="first">First material</span> };
  const secondInsertion = { id: "plan:second", anchor: { assistantEventId: "assistant:answer", afterPartId: "answer", isolateProcess: true }, content: <span data-material="second">Second material</span> };
  const surface = await workspace({ width: 900, actions: false, children: thread({
    events, turn, turns: [turn], insertions: [firstInsertion],
    renderEventCapabilities: () => <span data-capability>Capability</span>,
  }) });
  await expect.poll(() => surface.host.querySelector('[data-material="first"]')).toBeTruthy();
  const copy = surface.host.querySelector<HTMLElement>(".assistant-message__copy")!;
  const first = surface.host.querySelector<HTMLElement>('[data-material="first"]')!;
  const capability = surface.host.querySelector<HTMLElement>("[data-capability]")!;
  expect(copy).not.toBeNull();
  expect(capability).not.toBeNull();
  expect(first.compareDocumentPosition(copy) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(capability.compareDocumentPosition(copy) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  await surface.view.rerender(<ChatWorkspace embedded active scope="change" changeContext={null} title="Session" chatLabel="Discussion" backNavigation={null} viewTabs={null}
    lifecycle="established" archiveDisabled={false} archiveLabel="Archive" sessionViews={[]} workRoundLabel="Work rounds" actionsLabel="Session actions" closeLabel="Close">
    {thread({ events, turn, turns: [turn], insertions: [firstInsertion, secondInsertion], renderEventCapabilities: () => <span data-capability>Capability</span> })}
  </ChatWorkspace>);
  await expect.poll(() => surface.host.querySelector('[data-material="second"]')).toBeTruthy();
  const later = surface.host.querySelector<HTMLElement>('[data-material="second"]')!;
  const laterCopy = surface.host.querySelector<HTMLElement>(".assistant-message__copy")!;
  expect(later.compareDocumentPosition(laterCopy) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(first.compareDocumentPosition(later) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  surface.host.remove();
});

test("窄窗中短工具字段同行，长值可达且页面无横向溢出", async () => {
  mockRuntime();
  const longValue = "很长的工具输出 ".repeat(80);
  const events: SessionEvent[] = [
    { eventId: "user:tool", sequence: 1, kind: "userMessage", source: "sdable", content: "检查文件", parts: [] },
    { eventId: "assistant:tool", sequence: 2, kind: "assistantMessage", content: "", parts: [
      { id: "tool", kind: "toolCall", text: "", toolName: "read_file",
        arguments: JSON.stringify({ path: "a.ts", line: 12 }),
        argumentsTruncated: false, result: JSON.stringify({ content: longValue }), resultTruncated: false,
        actionExecutionId: null, status: "complete" },
    ] },
  ];
  const surface = await workspace({ width: 360, actions: false, children: thread({ events }) });
  await expect.poll(() => surface.host.querySelector("details.assistant-activity__item")).toBeTruthy();
  const trigger = surface.host.querySelector<HTMLElement>("details.assistant-activity__item > summary")!;
  await userEvent.click(trigger);
  await expect.poll(() => surface.host.querySelector(".tool-details__fields")).toBeTruthy();
  const fields = [...surface.host.querySelectorAll<HTMLElement>(".tool-details__fields > div")];
  expect(fields.length).toBeGreaterThanOrEqual(2);
  expect(Math.abs(fields[0]!.getBoundingClientRect().top - fields[1]!.getBoundingClientRect().top)).toBeLessThanOrEqual(2);
  const viewport = surface.host.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  expect(viewport.scrollWidth).toBeLessThanOrEqual(viewport.clientWidth + 1);
  expect(surface.host.scrollWidth).toBeLessThanOrEqual(surface.host.clientWidth + 1);
  const longText = [...surface.host.querySelectorAll<HTMLElement>(".tool-details__text summary")].find(node => node.textContent?.includes("很长的工具输出") || node.textContent?.includes("content"));
  expect(longText).toBeTruthy();
  surface.host.remove();
});

test("深色主题保留阅读轴与 Composer 单层轮廓", async () => {
  mockRuntime();
  document.documentElement.dataset.theme = "dark";
  try {
    const surface = await workspace({ width: 1004, workRound: true, actions: true, children: thread() });
    await expect.poll(() => surface.host.querySelector(".assistant-message")).toBeTruthy();
    const viewport = surface.host.querySelector<HTMLElement>(".assistant-thread__viewport")!;
    const composer = surface.host.querySelector<HTMLElement>(".assistant-composer")!;
    const message = surface.host.querySelector<HTMLElement>(".assistant-message--assistant")!.getBoundingClientRect();
    expect(getComputedStyle(viewport).backgroundColor).not.toBe("rgb(255, 255, 255)");
    expect(getComputedStyle(composer).borderTopWidth).toBe("0px");
    expect(getComputedStyle(composer).boxShadow).toContain("inset");
    expect(Math.abs(message.left - 132)).toBeLessThanOrEqual(1);
    expect(Math.abs(message.width - 740)).toBeLessThanOrEqual(2);
    surface.host.remove();
  } finally {
    delete document.documentElement.dataset.theme;
  }
});


test("聊天字号字重遵循内容角色，品牌水印仅作不可点击装饰", async () => {
  mockRuntime();
  const content = "# 标题\n\n**重点** 正文";
  const events: SessionEvent[] = [
    { eventId: "user:voice", sequence: 1, kind: "userMessage", source: "sdable", content: "用户问题", parts: [] },
    { eventId: "assistant:voice", sequence: 2, kind: "assistantMessage", content, parts: [messagePartFixture({ id: "voice", kind: "text", text: content, status: "complete" })] },
  ];
  const surface = await workspace({ width: 900, actions: false, children: thread({ events }) });
  await expect.poll(() => surface.host.querySelector(".assistant-markdown")).toBeTruthy();
  const markdown = surface.host.querySelector<HTMLElement>(".assistant-markdown")!;
  await expect.poll(() => markdown.textContent).toContain("标题");
  await expect.poll(() => markdown.textContent).toContain("重点");
  const uiSize = parseFloat(getComputedStyle(surface.host.querySelector<HTMLElement>(".assistant-thread")!).getPropertyValue("--font-size-body"));
  expect(uiSize).toBe(12);
  expect(parseFloat(getComputedStyle(markdown).lineHeight)).toBeCloseTo(23.1, 1);
  expect(parseFloat(getComputedStyle(markdown).fontSize)).toBeCloseTo(uiSize * 7 / 6, 1);
  expect(getComputedStyle(markdown).fontWeight).toBe("450");
  expect(getComputedStyle(markdown.querySelector("h1")!).fontWeight).toBe("600");
  expect(getComputedStyle(markdown.querySelector("strong")!).fontWeight).toBe("600");
  const bubble = surface.host.querySelector<HTMLElement>(".assistant-message__user-bubble")!;
  expect(parseFloat(getComputedStyle(bubble).fontSize)).toBeCloseTo(uiSize * 7 / 6, 1);
  expect(getComputedStyle(bubble).fontWeight).toBe("450");
  const watermark = surface.host.querySelector<HTMLElement>(".assistant-composer__agent-watermark")!;
  const clip = watermark.closest<HTMLElement>(".assistant-composer__agent-clip")!;
  expect(clip.getAttribute("aria-hidden")).toBe("true");
  expect(getComputedStyle(watermark).pointerEvents).toBe("none");
  for (const theme of ["light", "dark"]) {
    surface.host.dataset.theme = theme;
    const mark = getComputedStyle(watermark);
    const background = getComputedStyle(watermark.closest(".assistant-composer")!).backgroundColor;
    const channel = (rgb: string) => Number(rgb.match(/\d+/)![0]) / 255;
    const luminance = (gray: number) => gray <= .04045 ? gray / 12.92 : ((gray + .055) / 1.055) ** 2.4;
    const base = channel(background);
    const ink = base + (channel(mark.color) - base) * Number(mark.opacity);
    expect((luminance(Math.max(base, ink)) + .05) / (luminance(Math.min(base, ink)) + .05)).toBeGreaterThanOrEqual(3);
  }
  expect(getComputedStyle(watermark).transform).not.toBe("none");
  expect(getComputedStyle(watermark).backgroundColor).toBe("rgba(0, 0, 0, 0)");
  expect(surface.host.querySelector(".assistant-composer__icon-button")).not.toBeNull();
  surface.host.remove();
});
