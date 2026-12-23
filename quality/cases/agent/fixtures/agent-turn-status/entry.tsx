import { useProjectScope } from "@desktop/state/project/useProjectStore";
import type {
  AgentTurn,
  SessionEvent,
  AgentContextPreparation,
} from "@desktop/types/session";
import { agentSessionFixture } from "../../../../fixtures/data/domain-data";
import { assistantThreadFixtureProps } from "../../../../fixtures/data/assistant-thread";
import { fixture } from "./state";
import { useRef, useState } from "react";
import { render } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { AssistantThread } from "@desktop/features/chat/AssistantThread";
import { useAgentSessionRuntime } from "@desktop/features/projects/useAgentSessionRuntime";
import { projectChatMessageUpdate } from "@desktop/features/projects/chatEventProjection";
export type View = {
  direct: boolean;
  id: string | null;
  active: boolean;
  turn: AgentTurn | null;
  events: SessionEvent[];
  contextPreparation: AgentContextPreparation | null;
  streamId?: string | null;
};
export function mountFixture(container: HTMLElement) {
  fixture.reads = [];
  function Harness() {
    const [view, setView] = useState<View>({
      direct: true,
      id: null,
      active: false,
      turn: null,
      events: [],
      contextPreparation: null,
    });
    const selected = useRef<string | null>(null);
    selected.current = view.id;
    const projectScope = useProjectScope("p");
    const runtime = useAgentSessionRuntime({
      projectScope,
      desktop: !view.direct,
      locale: "en-US",
      errorCopy: useRef("Error"),
      evidenceReviewBySessionId: {},
      agentSessions: view.id
        ? [
            agentSessionFixture({
              id: view.id,
              projectId: "p",
              status: "connected",
              adapter: "codex",
              sessionSpace: "changes",
              subject: null,
            }),
          ]
        : [],
      selectedChange: null,
      behaviorPanel: null,
      selectedChatSessionId: view.id,
      selectedChatSessionIdRef: selected,
      pendingSessionRequest: null,
      projectedActiveSessionIds: view.active && view.id ? [view.id] : [],
      activeDraftSessionIdRef: useRef(null),
      agentConfiguration: null,
      intentProjection: null,
      agentMetadata: {
        configurationRevision: "fixture",
        definitions: [],
        entries: {},
        conversationAvailable: {},
      },
      agentModels: {},
    });
    fixture.setView = (value) =>
      flushSync(() => setView((current) => ({ ...current, ...value })));
    fixture.deliver = (update) =>
      flushSync(() =>
        setView((current) => {
          const projected = projectChatMessageUpdate(
            current.id
              ? { kind: "established", sessionId: current.id }
              : { kind: "draft" },
            current.streamId ?? null,
            current.events,
            update,
            current.contextPreparation,
          );
          return {
            ...current,
            events: projected.events,
            contextPreparation: projected.contextPreparation,
          };
        }),
      );
    fixture.begin = () =>
      flushSync(() =>
        runtime.beginAgentTurn({
          sessionId: view.id ?? "draft",
          streamSessionId: view.id ?? "draft",
          startedAtMs: Date.now(),
          requestedTurnId: "turn:next",
        }),
      );
    const labels = assistantThreadFixtureProps();
    return (
      <>
        <output id="fact">{JSON.stringify(runtime.latestAgentTurn)}</output>
        <output id="failure">{runtime.latestAgentTurnError}</output>
        <AssistantThread
          projectId="p"
          permissionModes={["requestApproval", "approveForMe", "fullAccess"]}
          {...labels}
          sessionId={view.id ?? undefined}
          composerIdentity={view.id ?? "draft"}
          composerKey={view.id ?? "draft"}
          events={view.events}
          contextPreparation={view.contextPreparation}
          turn={view.direct ? view.turn : runtime.latestAgentTurn}
          submissionPending={
            view.direct ? view.active : Boolean(runtime.activeAgentTurn)
          }
          isRunning={view.direct ? view.active : runtime.sendingAgentMessage}
          locale="en-US"
          agents={[]}
          agent="codex"
          onAgentChange={() => {}}
          permissionMode="approveForMe"
          onPermissionModeChange={() => {}}
        />
      </>
    );
  }
  return render(<Harness />, { container });
}
