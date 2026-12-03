import assert from "node:assert/strict";
import { InteractionAnchorOwner } from "./presentation/interactionAnchors";
import { projectChatMessageUpdate } from "../projects/chatEventProjection";
import { test } from "vitest";
import { definitionRevisionAnchor, interactionContinuationIds, interactionPlacements, interactionTimeline, projectGovernanceTimeline, revisionTimelinePresentation, resegmentOwner } from "./interactionTimeline.ts";
import type { SessionEvent, SessionMessagePart } from "../../types/session.ts";
import type { AgentInteractionRequest } from "../../types/agentInteraction.ts";
import type { AgentTurn } from "../../types/session.ts";

function textPart(id: string, text: string, status: SessionMessagePart["status"] = "complete"): SessionMessagePart {
  return { id, kind: "text", text, status, toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null };
}

function event(eventId: string, kind: SessionEvent["kind"], content: string, parts: SessionMessagePart[] = [], source: SessionEvent["source"] = null): SessionEvent {
  return { eventId, sequence: 1, kind, source, content, parts };
}

function answer(assistantEventId: string, afterPartId: string): SessionEvent {
  return event("user-input:one", "systemNotice", "问题回答", [{
    ...textPart("response", "Which layout?\nCompact"),
    arguments: JSON.stringify({ assistantEventId, afterPartId, questionAnswers: [{ question: "Which layout?", answer: "Compact" }] }),
  }], "sdable");
}

test("revision anchor consumes the Host source despite missing or truncated tool output", () => {
  const request: AgentInteractionRequest = { requestId: "interaction:s:call", sessionId: "s", turnId: "turn", revision: 0, processed: false, presentation: "blocker", payload: { kind: "definitionRevision", arguments: { proposalRevision: 2, proposalFingerprint: "p", submissionFingerprint: "f" } }, definitionProposal: { actionable: true, unavailableReason: null } };
  request.sourceAnchor = { assistantEventId: "assistant:turn", afterPartId: "tool" };
  const part = { ...textPart("tool", ""), kind: "toolCall" as const, toolName: "sdable_propose_definition_revision", result: JSON.stringify({ status: "awaitingHumanConfirmation", interactionId: request.requestId, definitionRevision: { revision: 2 } }) };
  const source = event("assistant:turn", "assistantMessage", "", [part]);
  const turns = [{ id: "turn", sessionId: "s", eventId: source.eventId }] as AgentTurn[];
  assert.deepEqual(definitionRevisionAnchor(request, "s", [source], turns), { assistantEventId: source.eventId, afterPartId: "tool" });
  assert.deepEqual(definitionRevisionAnchor({ ...request, processed: true }, "s", [source], turns), { assistantEventId: source.eventId, afterPartId: "tool" });
  for (const messages of [[], [source, source], [{ ...source, parts: [part, part] }]]) assert.equal(definitionRevisionAnchor(request, "s", messages, turns), null);
  assert.equal(definitionRevisionAnchor(request, "other", [source], turns), null);
  assert.equal(definitionRevisionAnchor(request, "s", [source], []), null);
  assert.equal(definitionRevisionAnchor({ ...request, sourceAnchor: null }, "s", [source], turns), null);
  assert.deepEqual(definitionRevisionAnchor(request, "s", [{ ...source, parts: [{ ...part, status: "incomplete", result: null, resultTruncated: true }] }], turns), request.sourceAnchor);
  assert.deepEqual(definitionRevisionAnchor(request, "s", [{ ...source, parts: [{ ...part, result: "unrelated display" }] }], turns), request.sourceAnchor);
  const projected = revisionTimelinePresentation([source], [{ assistantEventId: source.eventId, afterPartId: part.id }]);
  assert.equal(projected[0]?.parts[0]?.result, null);
  assert.equal(source.parts[0]?.result, part.result);
});

test("持久身份和结果一致时原 Part 优先，其次才是已恢复的接续", () => {
  const original = event("assistant:one", "assistantMessage", "", [textPart("request", "")]);
  const response = answer("assistant:one", "request");
  const continuation = event("user:next", "userMessage", "continuation", [], "sdable");
  const request: AgentInteractionRequest = { requestId: "one", sessionId: "s", turnId: "first", revision: 1, processed: true, presentation: "blocker", historyText: "Which layout?\nCompact", continuation: { commandId: "cmd", turnId: "next", error: null }, payload: { kind: "questions", arguments: { questions: [] } } };
  const turns = [{ id: "first", sessionId: "s", eventId: original.eventId }, { id: "next", sessionId: "s", eventId: "assistant:next" }] as AgentTurn[];
  const resolve = (messages: SessionEvent[], requests = [request], current = "s") => interactionPlacements(current, messages, [response], requests, turns).get(response.eventId);
  assert.equal(resolve([original, continuation])?.at, "origin");
  assert.equal(resolve([continuation])?.at, "continuation");
  assert.equal(resolve([])?.at, "unplaced");
  assert.equal(resolve([continuation], [request], "other"), undefined);
  assert.equal(resolve([continuation, continuation])?.at, "unplaced");
  assert.equal(resolve([continuation], [{ ...request, historyText: "different" }]), undefined);
  assert.equal(interactionContinuationIds("s", [continuation], [{ ...request, historyText: "different" }], turns).has(continuation.eventId), true);
  assert.equal(interactionContinuationIds("other", [continuation], [request], turns).size, 0);
  assert.equal(resolve([continuation], [request, { ...request, requestId: "other" }])?.at, "unplaced");
  const partialTurns = [turns[1]!];
  const partial = interactionPlacements("s", [original, continuation], [response], [request], partialTurns);
  assert.equal(partial.get(response.eventId)?.at, "continuation");
  const projected = projectGovernanceTimeline([original, continuation], [response]);
  const timeline = interactionTimeline(projected.events, [], partial);
  assert.equal(timeline.filter(item => item.eventId === response.eventId).length, 0, "接续承载答案时原位置不得再次插入");
  const full = interactionPlacements("s", [original, continuation], [response], [request], turns);
  assert.equal(interactionTimeline(projected.events, [], full).filter(item => item.eventId === response.eventId).length, 1);
  const missingTurn = interactionPlacements("s", [original], [response], [request], []);
  assert.equal(missingTurn.get(response.eventId)?.at, "unplaced");
  assert.equal(interactionTimeline(projectGovernanceTimeline([original], [response]).events, [], missingTurn).filter(item => item.eventId === response.eventId).length, 0);
});

test("an anchored answer occupies its unique Part position and never keeps a separate copy", () => {
  const assistant = event("assistant:one", "assistantMessage", "", [
    textPart("before", "Before"),
    textPart("request", ""),
    textPart("after", "After"),
  ]);
  const response = answer("assistant:one", "request");
  const earlierPage = [event("assistant:older", "assistantMessage", "Earlier", [textPart("older", "Earlier")])];
  assert.deepEqual(projectGovernanceTimeline(earlierPage, [response]).unplaced, [response]);
  const afterEarlierPage = projectGovernanceTimeline([...earlierPage, assistant], [response]);
  assert.deepEqual(afterEarlierPage.unplaced, []);
  assert.equal(afterEarlierPage.events.filter(item => item.eventId === response.eventId).length, 1);
  const projected = projectGovernanceTimeline([assistant], [response]);
  assert.deepEqual(projected.unplaced, []);
  assert.deepEqual(interactionTimeline(projected.events).map(item => item.kind === "systemNotice" ? item.eventId : item.content), ["Before", "user-input:one", "After"]);
  assert.equal(interactionTimeline(projected.events).filter(item => item.eventId === response.eventId).length, 1);
  assert.equal(projectGovernanceTimeline([assistant, response], [response]).events.filter(item => item.eventId === response.eventId).length, 1);
});

test("a read-only boundary splits display around the original Part and survives paging and replay", () => {
  const assistant = event("assistant:review", "assistantMessage", "full message", [
    textPart("before", "Keep this before."),
    { ...textPart("review-call", ""), kind: "toolCall", toolName: "sdable_submit_ready_request", arguments: "{}", result: "{\"requestId\":\"request:1\"}" },
    { ...textPart("after", "Keep this after."), kind: "reasoning", text: "private reasoning" },
  ]);
  const response = answer("assistant:review", "review-call");
  const boundary = { assistantEventId: "assistant:review", afterPartId: "review-call" };
  const oldPage = [event("assistant:older", "assistantMessage", "older", [textPart("older", "older")])];

  assert.deepEqual(interactionTimeline(oldPage, [boundary]), oldPage);
  const events = [...oldPage, assistant, response];
  const projected = interactionTimeline(events, [boundary]);
  assert.equal(projected[1]?.eventId, assistant.eventId);
  assert.equal(projected[2]?.eventId, response.eventId);
  assert.equal(projected[1]?.presentationLastSegment, false);
  assert.equal(projected[3]?.presentationLastSegment, true);
  assert.notEqual(projected[3]?.eventId, assistant.eventId);
  const withEarlierBoundary = interactionTimeline(events, [{ assistantEventId: assistant.eventId, afterPartId: "before" }, boundary]);
  assert.equal(withEarlierBoundary.at(-1)?.eventId, projected.at(-1)?.eventId,
    "an added earlier boundary cannot change the identity of an existing later segment");
  const displayedParts = projected.filter(item => item.presentationOwnerEventId === assistant.eventId || item.eventId === assistant.eventId)
    .flatMap(item => item.parts);
  assert.deepEqual(displayedParts.map(part => part.id), assistant.parts.map(part => part.id));
  assert.deepEqual(displayedParts, assistant.parts);
  assert.equal(projected.filter(item => item.eventId === response.eventId).length, 1);
  assert.deepEqual(interactionTimeline(events, [boundary]), projected);
  assert.deepEqual(events, [...oldPage, assistant, response]);
});

test("an unloaded, synthetic, or ambiguous assistant leaves the answer readable outside the timeline", () => {
  const response = answer("assistant:one", "request");
  const synthetic = event("provider-history:1:0", "assistantMessage", "", [textPart("request", "")]);
  assert.deepEqual(projectGovernanceTimeline([synthetic], [response]).unplaced, [response]);
  const target = event("assistant:one", "assistantMessage", "", [textPart("request", "")]);
  assert.deepEqual(projectGovernanceTimeline([target], [response]).unplaced, []);
  assert.deepEqual(projectGovernanceTimeline([target, target], [response]).unplaced, [response]);
  const duplicatePart = event("assistant:one", "assistantMessage", "", [textPart("request", ""), textPart("request", "")]);
  assert.deepEqual(projectGovernanceTimeline([duplicatePart], [response]).unplaced, [response]);
});

test("a verified Human confirmation shares its exact event identity without conferring new authority", () => {
  const confirmation = event("user:confirm", "humanCommand", "Confirm this Definition", [], "sdable");
  assert.deepEqual(projectGovernanceTimeline([confirmation], [confirmation]).unplaced, []);
  assert.deepEqual(projectGovernanceTimeline([event("other-confirmation", "humanCommand", confirmation.content, [], "sdable")], [confirmation]).unplaced, [confirmation]);
  assert.deepEqual(projectGovernanceTimeline([event("provider-history:2:1", "userMessage", confirmation.content)], [confirmation]).unplaced, [confirmation]);
});

test("无锚点或冲突响应不进入聊天流，实际接续仍保留原正文", () => {
  const response = answer("assistant:one", "request");
  const continuation = event("user:next", "userMessage", "实际等价回答", [textPart("body", "实际等价回答")], "sdable");
  for (const owners of [[], [event("assistant:one", "assistantMessage", "", [textPart("different", "")])]]) {
    const timeline = interactionTimeline([...owners, response, continuation]);
    assert.equal(timeline.some(item => item.eventId === response.eventId), false);
    assert.equal(timeline.find(item => item.eventId === continuation.eventId)?.parts[0]?.text, "实际等价回答");
  }
});


test("live text reuses verified interaction placement and page changes can restore it", () => {
  const anchor = { assistantEventId: "assistant:turn", afterPartId: "text" };
  const part = textPart("text", "hello");
  const original = event(anchor.assistantEventId, "assistantMessage", "", [part]);
  const request: AgentInteractionRequest = { requestId: "request", sessionId: "s", turnId: "turn", revision: 1,
    processed: false, presentation: "blocker", sourceAnchor: anchor, payload: { kind: "url", arguments: { message: "Open reference", url: "https://example.com" } } };
  const owner = new InteractionAnchorOwner();
  const inputs = { sessionId: "s", requests: [request], events: [original], turn: null,
    turns: [{ id: "turn", sessionId: "s", eventId: original.eventId }] as AgentTurn[] };
  const placed = owner.update(inputs);
  assert.deepEqual(placed, [{ request, anchor }]);
  const updated = projectChatMessageUpdate({ kind: "established", sessionId: "s" }, null, inputs.events, {
    sessionId: "s", streamSessionId: "s", eventId: original.eventId, sequence: original.sequence,
    historySnapshotGeneration: 1, revision: 1, partCount: 1, parts: [{ index: 0, appendText: true, part: { ...part, text: "!" } }],
  });
  assert.equal(updated.status, "applied");
  assert.equal(owner.update({ ...inputs, events: updated.events }), placed);
  assert.deepEqual(owner.update({ ...inputs, events: [original, original] }), []);
  assert.deepEqual(owner.update(inputs), [{ request, anchor }]);
});

test("steered async answers reuse the persisted input without inventing a second Turn", () => {
  const input = event("user:steered", "userMessage", "Which layout?\nCompact", [], "sdable");
  const response = answer("assistant:old", "request");
  const request: AgentInteractionRequest = { requestId: "one", sessionId: "s", turnId: "old", revision: 1,
    processed: true, presentation: "modal", historyText: "Which layout?\nCompact",
    continuation: { commandId: "stable", turnId: "steered", error: null },
    payload: { kind: "questions", arguments: { questions: [] } } };
  assert.deepEqual([...interactionContinuationIds("s", [input], [request], [])], [input.eventId]);
  const placements = interactionPlacements("s", [input], [response], [request], []);
  assert.equal(placements.get(response.eventId)?.at, "continuation");
  assert.equal(placements.get(response.eventId)?.continuationId, input.eventId);
  assert.equal(interactionContinuationIds("s", [{...input, source: "composer"}], [request], []).size, 0);
  assert.equal(interactionContinuationIds("s", [input, input], [request], []).size, 0);
  assert.equal(interactionContinuationIds("other", [input], [request], []).size, 0);
});


test("verified revision display strips lazy body ranges in initial and incremental paths", () => {
  const source = event("owner", "assistantMessage", "", [{ ...textPart("tool", "proposal body"), kind: "toolCall",
    arguments: "proposal arguments", result: "proposal result", displayRanges: {} }]);
  const anchors = [{ assistantEventId: "owner", afterPartId: "tool" }];
  const initial = revisionTimelinePresentation([source], anchors)[0]!.parts[0]!;
  assert.equal(initial.arguments, null);
  assert.equal(initial.result, null);
  assert.equal(initial.displayRanges, undefined);
  assert.equal(source.parts[0]!.arguments, "proposal arguments");
  assert.deepEqual(source.parts[0]!.displayRanges, {});
  const incremental = resegmentOwner(source, { boundaries: new Map(), responseEvents: new Map(), steering: new Map() }, anchors);
  assert.equal(incremental?.own[0]?.parts[0]?.displayRanges, undefined);
});
