import { useLayoutEffect } from "react";
import { cleanup, renderHook, type RenderHookResult } from "vitest-browser-react/pure";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { createProjectStore } from "../../state/project/projectStore";
import { afterEach, beforeEach, vi } from "vitest";
import { getProjectionSignal, type ProjectionSignal } from "../../actions/subscriptions";
import { setProjectionExitPaused } from "../../actions/readAdmission";
import type { AgentEventPage, AgentMessageUpdate, AgentSession, DefinitionMaterialPage, DefinitionQualification, SessionEvent } from "../../types/session.ts";
import type { SessionRealtimeEvent } from "../../types/sessionRealtime.ts";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data.ts";
import { useAgentHistory } from "./useAgentHistory.ts";
import { withSessionTranscript } from "./history/historyReader.ts";
import { interactionTimeline } from "../chat/interactionTimeline.ts";

const hooks = vi.hoisted(() => ({
  read: (..._args: unknown[]): Promise<AgentEventPage> => Promise.reject(new Error("Unconfigured read")),
  material: (..._args: unknown[]): Promise<DefinitionMaterialPage> => Promise.reject(new Error("Unconfigured material read")),
  qualify: async (_sessionId: string, proposalEventId: string): Promise<DefinitionQualification> => ({
    proposalEventId, fingerprint: `fingerprint:${proposalEventId}`, state: "eligible", reason: null, basis: `basis:${proposalEventId}`, diagnostics: [],
  }),
  update: (update: AgentMessageUpdate) => emit("sdable-agent-message-updated", update),
  steeringCommitted: (sessionId: string) => emit("sdable-agent-steering-committed", sessionId),
  focus: () => { window.dispatchEvent(new Event("focus")); },
  visibility: () => { document.dispatchEvent(new Event("visibilitychange")); },
  subagent: (payload: { parentSessionId: string; sessionId: string }) => emit("sdable-subagent-updated", payload),
  sequence: 0,
  realtime: (payload: SessionRealtimeEvent) => emit("sdable-session-realtime", { ...payload, sequence: ++hooks.sequence }),
}));
export async function emitProjectionSignal(signal: ProjectionSignal) {
  if (signal.reason === "visibility") {
    setProjectionExitPaused(true);
    setProjectionExitPaused(false);
    return;
  }
  await emit("sdable-projection-invalidated", {
    ...signal, revision: getProjectionSignal().revision + (signal.domain === null ? 2 : 1),
    domain: signal.domain ?? "session", projectId: signal.projectId ?? "other",
  });
}

beforeEach(() => {
  hooks.sequence = 0;
  vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame"] });
  mockIPC((command, payload) => {
    const args = payload as Record<string, any>;
    if (command === "get_projection_invalidation_revision") return getProjectionSignal().revision;
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: args.sessionId, epoch: "e", sequence: hooks.sequence });
    if (command === "list_agent_events") return hooks.read(args.sessionId, args.beforeCursor, args.limit, args.retryHistory, args.restoreAgentHistory, args.includeDefinitionMaterials);
    if (command === "read_definition_materials") return hooks.material(args.sessionId);
    if (command === "read_definition_qualification") return hooks.qualify(args.projectId, args.proposalEventId);
    throw new Error(`Unexpected command: ${command}`);
  }, { shouldMockEvents: true });
});
afterEach(async () => {
  await cleanup();
  clearMocks();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function harness(projectScope = createProjectStore("project"), observeBootstrap = false) {
  const requests: ((page: AgentEventPage) => void)[] = [];
  const failures: ((reason: unknown) => void)[] = [];
  const calls: unknown[][] = [];
  hooks.read = (...args) => {
    calls.push(args);
    return new Promise((resolve, reject) => { requests.push(resolve); failures.push(reject); });
  };
  let bootstrap = true;
  hooks.material = (...args) => {
    const first = bootstrap;
    bootstrap = false;
    if (first && !observeBootstrap) {
      return Promise.resolve(materialPage(page("entry materials")));
    }
    calls.push([args[0], null, 50, false, false]);
    return new Promise((resolve, reject) => {
      requests.push((value: AgentEventPage) => resolve(materialPage(value)));
      failures.push(reject);
    });
  };
  const frame = () => vi.advanceTimersToNextFrame();
  const harnessArgs = { projectScope, session: agentSessionFixture({ id: "session", projectId: "project", adapter: "codex", status: "connected",
    providerSessionId: "provider", providerWorkspace: "/workspace" }), enabled: true, refreshKey: "initial",
  visibleSessionId: (): string | null => harnessArgs.session.id, onGovernanceRead: async (_session: AgentSession, _sequence: number) => {} };
  let view: RenderHookResult<ReturnType<typeof useAgentHistory>, undefined> | undefined;
  let act!: RenderHookResult<unknown, unknown>["act"];
  const render = async (beforeEffects?: (history: ReturnType<typeof useAgentHistory>) => void) => {
    if (view) await view.rerender();
    else view = await renderHook(() => {
      const history = useAgentHistory(harnessArgs);
      useLayoutEffect(() => {
        const releaseMaterials = observeBootstrap ? history.retainMaterials() : undefined;
        beforeEffects?.(history);
        return releaseMaterials;
      }, [history.retainMaterials]);
      return history;
    });
    act = view.act;
    return view.result.current;
  };
  const read = async () => { await view!.act(() => {}); return view!.result.current; };
  const release = async () => {
    const current = view;
    view = undefined;
    await current?.unmount();
  };
  let definitionRevision = 0;
  const definition = (patch: Partial<{ cause: string; sessionRevision: number; changeRevision: number; sessionId: string | null; changeId: string | null }> = {}) => {
    const payload = { sessionRevision: ++definitionRevision, changeRevision: 1, cause: "projectPlanChanged", materialRef: null, ...patch };
    return hooks.realtime({ epoch: "e", sequence: definitionRevision, kind: "definition", projectId: "project",
      sessionId: patch.sessionId === undefined ? "session" : patch.sessionId,
      changeId: patch.changeId === undefined ? null : patch.changeId, entityId: null, payload });
  };
  return { args: harnessArgs, requests, failures, calls, render, read, frame, act(callback: () => unknown) { return act(callback); }, definition, release, dispose: release };
}
function assistant(text: string): SessionEvent {
  return { eventId: "assistant", sequence: 1, kind: "assistantMessage", content: text, parts: [{ id: "p", kind: "text", text,
    status: "running", toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null }] };
}
function user(id = "S", sequence = 2): SessionEvent {
  return { eventId: id, sequence, kind: "userMessage", content: id, parts: [] };
}
function page(text: string, generation = 1, offset = 1): AgentEventPage {
  return { messages: [assistant(text), user()], messageRevisions: {}, historySnapshotGeneration: generation,
    steeringBoundaries: [{ userEventId: "S", assistantEventId: "assistant", parts: [{ partId: "p", textOffsetUtf16: offset }] }],
    beforeCursor: null, hasMore: false, history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null,
    definitionSaveCommands: [], definitionSaveResults: [] };
}
function materialPage(value: AgentEventPage): DefinitionMaterialPage {
  return { definitionPlans: value.definitionPlans ?? [], governanceEvents: value.governanceEvents,
    governanceReadThroughSequence: value.governanceReadThroughSequence,
    definitionSaveCommands: value.definitionSaveCommands, definitionSaveResults: value.definitionSaveResults };
}

const reading = (events: SessionEvent[]) => interactionTimeline(events).map(event => event.content);
const deliverTranscript = (h: ReturnType<typeof harness>, transcript: AgentEventPage, session = h.args.session) =>
  withSessionTranscript(h.args.projectScope, session, async () => ({ session, transcript }));

export { hooks, harness, assistant, user, page, materialPage, reading, deliverTranscript };
