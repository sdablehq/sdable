import assert from "node:assert/strict";
import { test } from "vitest";
import type { SessionEvent } from "../../../types/session";
import type { AgentInteractionRequest } from "../../../types/agentInteraction";
import { agentTurnFixture, messagePartFixture } from "../../../../../../quality/fixtures/data/domain-data";
import { createHistorySnapshot } from "../../../state/project/sessionState";
import { interactionPlacements, interactionTimeline, projectGovernanceTimeline, responseAnchor } from "../../chat/interactionTimeline";
import { mergeOrdinaryGovernance, withGovernancePage, type GovernancePage } from "./historyReader";

const historyText = "选择布局\n紧凑";
const answers = [{ question: "选择布局", answer: "紧凑" }];
const anchor = { assistantEventId: "assistant:original", afterPartId: "actual-request" };
const source: SessionEvent = { eventId: anchor.assistantEventId, sequence: 1, kind: "assistantMessage", content: "",
  parts: [messagePartFixture({ id: anchor.afterPartId, kind: "toolCall", status: "complete", toolName: "sdable_request_user_input" })] };
const turn = agentTurnFixture({ id: "original-turn", sessionId: "s", eventId: source.eventId, phase: "terminal", status: "completed", outcome: "completed" });
const request: AgentInteractionRequest = { requestId: "one", sessionId: "s", turnId: turn.id, revision: 1, processed: true,
  presentation: "blocker", historyText, payload: { kind: "questions", arguments: { questions: [] } } };
function response(metadata: Record<string, unknown> | null): SessionEvent {
  return { eventId: "user-input:one", sequence: 2, kind: "systemNotice", source: "sdable", content: "问题回答",
    parts: [messagePartFixture({ id: "user-input:one:text:0", kind: "text", status: "complete", text: historyText,
      arguments: metadata === null ? null : JSON.stringify(metadata) })] };
}
function inspect(records: SessionEvent[]) {
  const governance = projectGovernanceTimeline([source], records);
  const placements = interactionPlacements("s", governance.events, records, [request], [turn]);
  return { placement: placements.get("user-input:one"), timeline: interactionTimeline(governance.events, [], placements) };
}
const page = (governanceEvents: SessionEvent[]): GovernancePage => ({ governanceEvents, governanceReadThroughSequence: null,
  definitionSaveCommands: [], definitionSaveResults: [] });

test.each([false, true])("同一回答晚到来源可原位定位，旧页与重复读取不退化或复制：配对=%s", paired => {
  const metadata = paired ? { questionAnswers: answers } : null;
  const initial = response(metadata);
  const enriched = response({ afterPartId: anchor.afterPartId, ...(metadata ?? {}), assistantEventId: anchor.assistantEventId });
  let snapshot = withGovernancePage(createHistorySnapshot(), page([initial]));
  assert.equal(responseAnchor(snapshot.governanceEvents[0]!), null);
  assert.equal(inspect(snapshot.governanceEvents).placement?.at, "unplaced");
  assert.equal(inspect(snapshot.governanceEvents).timeline.filter(event => event.eventId === initial.eventId).length, 0);
  snapshot = withGovernancePage(snapshot, page([enriched]));
  const accepted = snapshot.governanceEvents[0]!;
  assert.deepEqual(responseAnchor(accepted), anchor);
  assert.equal(accepted.parts[0]!.text, initial.parts[0]!.text);
  for (const incoming of [[initial], [enriched], [JSON.parse(JSON.stringify(enriched)) as SessionEvent], []]) {
    snapshot = withGovernancePage(snapshot, page(incoming));
    assert.equal(snapshot.governanceEvents.length, 1);
    assert.equal(snapshot.governanceEvents[0], accepted);
    assert.deepEqual(responseAnchor(accepted), anchor);
    const placed = inspect(snapshot.governanceEvents);
    assert.equal(placed.placement?.at, "origin");
    assert.equal(placed.timeline.filter(event => event.eventId === initial.eventId).length, 1);
  }
  const reloaded = withGovernancePage(createHistorySnapshot(), page([enriched]));
  assert.equal(inspect(reloaded.governanceEvents).placement?.at, "origin");
});

test("来源补齐不得覆盖回答、配对、事件或Part身份，残缺来源不猜测修补", () => {
  const initial = response({ questionAnswers: answers });
  const enriched = response({ ...anchor, questionAnswers: answers });
  const changedPart = (fields: Partial<SessionEvent["parts"][number]>) => ({ ...enriched, parts: [{ ...enriched.parts[0]!, ...fields }] });
  for (const conflict of [
    { ...enriched, content: "另一个响应" }, { ...enriched, sequence: 9 }, { ...enriched, source: "delegated" as const },
    changedPart({ id: "other-part" }), changedPart({ text: "改过的答案" }), changedPart({ status: "failed" }),
    changedPart({ argumentsTruncated: true }), changedPart({ arguments: "{" }),
    response({ ...anchor, questionAnswers: [{ question: "选择布局", answer: "宽松" }] }),
    response({ assistantEventId: anchor.assistantEventId, questionAnswers: answers }),
    response({ assistantEventId: anchor.assistantEventId, afterPartId: "", questionAnswers: answers }),
  ]) {
    const merged = mergeOrdinaryGovernance([initial], [conflict]);
    assert.equal(merged[0], initial);
    assert.equal(inspect(merged).placement?.at, "unplaced");
  }
  for (const prior of [response({ assistantEventId: "fixed", questionAnswers: answers }), response({ ...anchor, questionAnswers: answers })]) {
    for (const incoming of [initial, enriched, response({ ...anchor, afterPartId: "conflicting-part", questionAnswers: answers })]) {
      assert.equal(mergeOrdinaryGovernance([prior], [incoming])[0], prior);
    }
  }
  const anchored = mergeOrdinaryGovernance([initial], [enriched])[0]!;
  assert.equal(mergeOrdinaryGovernance([anchored], [changedPart({ text: "改过的答案" })])[0], anchored);
});
