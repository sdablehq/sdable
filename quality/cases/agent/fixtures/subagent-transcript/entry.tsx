import { render } from "vitest-browser-react/pure";
import { assistantThreadFixtureProps } from "../../../../fixtures/data/assistant-thread";
import { messagePartFixture } from "../../../../fixtures/data/domain-data";
import type { SessionEvent } from "@desktop/types/session";
import { AssistantThread } from "@desktop/features/chat/AssistantThread";

export function mountFixture(container: HTMLElement) {
const base = assistantThreadFixtureProps({
  locale: "en-US",
  readOnly: true,
  composerKey: "fixture-input",
  agents: [],
  agent: "agent",
  permissionMode: "requestApproval",
  emptyLabel: "No messages",
  copyLabel: "Copy",
});
const event = (
  eventId: string,
  content: string,
  source: SessionEvent["source"] = "delegated",
  kind: SessionEvent["kind"] = "systemNotice",
): SessionEvent => ({ eventId, content, source, kind, sequence: 1, parts: [] });
const parentEvents = [
  event("user:parent", "Human task", "composer", "userMessage"),
  { ...event("user:subagent-result:child-turn", "Subagent result received"),
    parts: [messagePartFixture({ id: "user:subagent-result:child-turn:task", kind: "text", status: "complete", text: "Actual subagent result body\nOutgoing report" })] },
  event("assistant:parent", "Parent summary", null, "assistantMessage"),
];
const parentGovernance = [
  { id: "delegation-message:one", kind: { message: { delivery_digest: "Private coordination" } } },
  { id: "delegation-result:child-turn", kind: { result: { parent_turn_id: "turn:parent", child_turn_id: "child-turn", status: "completed", error: null, delivery_digest: "Internal result" } } },
].map(({ id, kind }) => event(id, JSON.stringify({ id, sequence: 1, sourceSessionId: "child",
  sourceTurnId: "child-turn", targetSessionId: "parent", kind })));
const followup = '{"sourceSessionId":"business:not-transport","message":"Incoming instruction","details":"Keep this JSON body"}';
const childEvents = [
  event("user:child", "Read the source"),
  { ...event("user:followup", followup),
    parts: [messagePartFixture({ id: "user:followup:task", kind: "text", status: "complete",
      text: followup })] },
];
return render(<>
    <section id="parent">
      <AssistantThread
        {...base}
        composerIdentity="parent"
        events={parentEvents}
        governanceEvents={parentGovernance}
      />
    </section>
    <section id="child">
      <AssistantThread
        {...base}
        composerIdentity="child"
        events={childEvents}
        delegatedParentSessionId="parent"
      />
    </section>
  </>, { container });
}
