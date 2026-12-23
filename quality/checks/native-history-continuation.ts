import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import type { AgentEventPage, AgentSession, AgentTurn } from "../../apps/desktop/src/types/session.ts";
import type { HistoryNodePage, HistoryPage } from "../../apps/desktop/src/types/history.ts";
import type { ChangeQueryPage } from "../../apps/desktop/src/types/changeQuery.ts";
import { enqueueNativeMessage, invoke, readSettledNativeTurn } from "./native-webdriver.ts";

export async function verifyPreparation(endpoint: string, sessionId: string, turn: AgentTurn) {
  const page = await invoke<AgentEventPage>(endpoint, sessionId, "list_agent_events", {
    sessionId: turn.sessionId, limit: 100, restoreAgentHistory: false,
  });
  const output = page.messages.find(message => message.kind === "assistantMessage" && message.eventId === turn.eventId);
  assert.ok(output, "Preparation output must belong to the actual Turn");
  const tools = output.parts.filter(part => part.kind === "toolCall"
    && part.toolName?.endsWith("sdable_get_openspec_definition_instructions"));
  assert.equal(tools.length, 1, "Expected exactly one preparation tool call in this Turn");
  const tool = tools[0]!;
  assert.equal(tool.status, "complete", "Definition preparation failed");
  assert.ok(tool.result || tool.toolData?.content?.length, "Missing preparation receipt");
  return { eventId: output.eventId, toolCallId: tool.id, toolName: tool.toolName, status: tool.status };
}

// The chat creation tool emits a changeCreated event, without the extra
// draft-creation action recorded by the desktop create_change command.
export async function verifyChatDraftHistory(endpoint: string, sessionId: string, projectId: string, changeId: string) {
  const args = { projectId, changeId, query: { limit: 100, cursor: null } };
  const timeline = await invoke<HistoryNodePage>(endpoint, sessionId, "get_change_history_nodes", args);
  const raw = await invoke<HistoryPage>(endpoint, sessionId, "get_change_history", args);
  assert.equal(timeline.nextCursor, null);
  assert.equal(raw.nextCursor, null);
  assert.deepEqual(raw.items.map(event => event.kind), ["changeCreated"]);
  const created = raw.items[0]!;
  assert.equal(created.changeId, changeId);
  assert.equal(created.projectId, projectId);
  assert.match(created.source.commandId ?? "", /^create-change-from-chat-/);
  assert.deepEqual(timeline.items.map(node => node.content), [{ kind: "event", eventKind: "changeCreated" }]);
  assert.equal(timeline.items[0]!.anchorEventId, created.eventId);
  return { timeline, raw };
}

interface DraftContinuation {
  projectId: string;
  firstDraftId: string;
  draftTitle: string;
  draftSession: AgentSession;
  draftTurnId: string;
  model: string;
  reasoningEffort: string | null;
}

export async function verifyDraftContinuation(endpoint: string, sessionId: string, input: DraftContinuation) {
  const { projectId, firstDraftId, draftTitle, draftSession, draftTurnId, model, reasoningEffort } = input;
  const continuedSessions = await invoke<AgentSession[]>(endpoint, sessionId, "list_agent_sessions", { projectId });
  const restored = continuedSessions.find(item => item.id === draftSession.id);
  assert.equal(restored?.providerSessionId, draftSession.providerSessionId);
  assert.equal(restored?.providerWorkspace, draftSession.providerWorkspace);
  const replay = await invoke<AgentEventPage>(endpoint, sessionId, "list_agent_events", {
    sessionId: draftSession.id, beforeCursor: null, limit: 50, retryHistory: false,
  }, 120_000);
  assert.ok(["loaded", "resumeOnly"].includes(replay.history.kind));
  if (replay.history.kind === "loaded") {
    let page = replay;
    while (!page.messages.some(message => message.kind === "userMessage" && message.content.includes(draftTitle)) && page.hasMore) {
      page = await invoke<AgentEventPage>(endpoint, sessionId, "list_agent_events", {
        sessionId: draftSession.id, beforeCursor: page.beforeCursor, limit: 50, retryHistory: false,
      }, 120_000);
    }
    assert.ok(page.messages.some(message => message.kind === "userMessage" && message.content.includes(draftTitle)), "Original input unavailable after restart");
  }
  const continuationTitle = `Native continuation ${randomUUID()}`;
  const continuationId = randomUUID();
  await enqueueNativeMessage(endpoint, sessionId, draftSession.id, continuationId, {
    model, reasoningEffort,
    serviceTier: null, content: `Continue this same conversation. Create exactly one additional simple Draft Change using sdable_create_change. Exact title: ${continuationTitle}. Description: Isolated continuation after native App restart. Do not edit files, run a Change, or Accept anything.`,
    images: [], outputLocale: "en-US", permissionMode: "requestApproval",
  });
  const continued = await readSettledNativeTurn(endpoint, sessionId, draftSession.id, projectId, continuationId);
  assert.equal(continued.turn?.id, continuationId);
  assert.equal(continued.turn?.status, "completed");
  assert.equal(continued.session.id, draftSession.id);
  assert.equal(continued.session.providerSessionId, draftSession.providerSessionId);
  assert.equal(continued.session.providerWorkspace, draftSession.providerWorkspace);
  const continuedTurns = await invoke<AgentTurn[]>(endpoint, sessionId, "list_agent_turns", { sessionId: draftSession.id });
  assert.deepEqual(continuedTurns.sort((a, b) => a.startedAtMs - b.startedAtMs).map(item => [item.id, item.status]),
    [[draftTurnId, "completed"], [continuationId, "completed"]]);
  const continuedDrafts = await invoke<ChangeQueryPage>(endpoint, sessionId, "query_changes", { projectId, query: { limit: 50 } });
  const next = continuedDrafts.items.find(item => item.change?.title === continuationTitle)?.change;
  assert.equal(next?.stage, "Draft");
  assert.notEqual(next.id, firstDraftId);
  const history = await verifyChatDraftHistory(endpoint, sessionId, projectId, next.id);
  assert.equal(continuedDrafts.items.find(item => item.change?.id === firstDraftId)?.change?.stage, "Draft");
  return { sessionId: continued.session.id, firstTurnId: draftTurnId, continuationId, history: replay.history.kind,
    createdChangeId: next.id, createdEventId: history.raw.items[0]!.eventId };
}
