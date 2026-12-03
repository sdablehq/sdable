import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { SessionEvent } from "../../types/session";
import { pageMessages } from "../projects/history/historyReader";
import { projectChatMessageUpdate } from "../projects/chatEventProjection";
import { AssistantThread } from "./AssistantThread";
import "../../styles/app.scss";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

test("同切点的两条 Steering 在正文截短和 Part 替换时逐条提示，切点恢复后重新分段", async () => {
  mockIPC(command => {
    if (command === "get_projection_invalidation_revision") return 0;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const sessionId = "steering-boundary-recovery";
  const assistantId = "assistant:answer";
  const prefix = "此前输出😀";
  const suffix = "后续输出";
  const reply = (text: string, id = "reply") => messagePartFixture({ id, kind: "text", text, status: "complete" });
  let events: SessionEvent[] = [
    { eventId: "user:start", sequence: 0, kind: "userMessage", content: "本轮起始", parts: [] },
    { eventId: assistantId, sequence: 1, kind: "assistantMessage", content: prefix + suffix, parts: [reply(prefix + suffix)] },
    ...["第一次调整", "第二次调整"].map((content, index): SessionEvent => {
      const eventId = `user:steer-${index}`;
      return { eventId, sequence: index + 2, kind: "userMessage", content, parts: [],
        steeringBoundary: { assistantEventId: assistantId, userEventId: eventId,
          parts: [{ partId: "reply", textOffsetUtf16: prefix.length }] } };
    }),
  ];
  const source = events;
  const boundaries = source.flatMap(event => event.steeringBoundary ? [event.steeringBoundary] : []);
  const readPage = async (text: string, partId = "reply") => {
    events = pageMessages({ messages: source.map(event => event.eventId === assistantId
      ? { ...event, content: text, parts: [reply(text, partId)] } : event),
      steeringBoundaries: boundaries, historySnapshotGeneration: ++revision, messageRevisions: {},
      hasMore: false, beforeCursor: null, history: { kind: "loaded" }, governanceEvents: [],
      governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [] });
    await view.rerender(frame());
  };
  const frame = () => <AssistantThread {...assistantThreadFixtureProps({ events, sessionId, readOnly: true })}
    interactionActive={false} />;
  const view = await render(frame());
  let revision = 0;
  const update = async (text: string, partId?: string) => {
    const next = projectChatMessageUpdate({ kind: "established", sessionId }, null, events, {
      streamSessionId: sessionId, sessionId, eventId: assistantId, sequence: 1, revision: ++revision,
      partCount: 1, historySnapshotGeneration: 1, parts: [{ index: 0, part: reply(text, partId), appendText: false }],
    });
    expect(next.status).toBe("applied");
    events = next.events;
    await view.rerender(frame());
  };

  const verify = async (body: string, split: boolean) => {
    const labels = [body, "第一次调整", "第二次调整", ...(split ? [suffix] : [])];
    for (const label of labels) {
      const item = page.getByText(label, { exact: true });
      await expect.element(item).toBeVisible();
      expect(item.elements()).toHaveLength(1);
    }
    const nodes = labels.map(label => page.getByText(label, { exact: true }).element());
    for (const [index, node] of nodes.slice(1).entries()) {
      expect(nodes[index]!.compareDocumentPosition(node) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    }
    for (const index of [0, 1]) {
      const row = page.elementLocator(document.querySelector(`[data-reading-message="user:steer-${index}"]`)!);
      const diagnostic = row.getByText("输入位置未确认", { exact: true });
      if (split) await expect.element(diagnostic).not.toBeInTheDocument();
      else await expect.element(diagnostic).toBeVisible();
    }
    console.log("Steering DOM", JSON.stringify(Array.from(document.querySelectorAll("[data-reading-message]"), row => ({
      id: row.getAttribute("data-reading-message"), body: row.textContent, status: row.querySelector(".assistant-message__user-status")?.textContent ?? null,
    }))));
    if (!split) await expect.element(page.getByText(suffix, { exact: true })).not.toBeInTheDocument();
    expect(document.querySelectorAll('[data-reading-message^="assistant:answer"]')).toHaveLength(split ? 2 : 1);
  };

  await verify(prefix, true);
  await update("截短");
  await verify("截短", false);
  await update(prefix + suffix);
  await verify(prefix, true);
  await readPage("截短");
  await verify("截短", false);
  await readPage("替换后的完整输出", "replacement");
  await verify("替换后的完整输出", false);
  await readPage(prefix + suffix);
  await verify(prefix, true);
});
