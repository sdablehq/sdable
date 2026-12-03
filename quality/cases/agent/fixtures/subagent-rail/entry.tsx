import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { agentSessionFixture } from "../../../../fixtures/data/domain-data";
import type { AgentSession } from "@desktop/types/session";
import { useState } from "react";
import { ProjectSessionRail } from "@desktop/features/projects/ProjectSessionRail";
import { locales } from "@desktop/i18n/locales";
declare const window: Window &
  typeof globalThis & {
    addChildren: (count: number) => void;
    updateChild: () => void;
    setChildRunning: (running: boolean) => void;
    selection: () => { selected: string; viewed: string | null };
    __TAURI_INTERNALS__: {
      invoke: (
        command: string,
        args: Record<string, unknown>,
      ) => Promise<unknown>;
      metadata?: { currentWindow: { label: string } };
      transformCallback?: (callback: (value: unknown) => void) => number;
      unregisterCallback?: (id: number) => void;
    };
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => void };
  };
export function mountFixture(container: HTMLElement) {

const activeSessions = new Set(["parent", "child-1"]);
const knownActivitySessions = new Set(["parent", "other", "child-1"]);
let activitySequence = 0;
const activitySnapshot = () => Array.from(knownActivitySessions).map(sessionId => ({
  sessionId,
  active: sessionId === "parent" ? activeSessions.has("child-1") : activeSessions.has(sessionId),
}));
function publishActivity() {
  activitySequence += 1;
  void emit("sdable-session-realtime", {
    epoch: "fixture", sequence: activitySequence, kind: "activity", projectId: "project",
    sessionId: null, changeId: null, entityId: null, payload: activitySnapshot(),
  });
  void emit("sdable-projection-invalidated", {
    revision: activitySequence, domain: "session", projectId: "project", resourceId: "child-1",
  });
}
mockIPC(
  async (command) => {
    if (command === "read_session_realtime_snapshot") {
      return { epoch: "fixture", sequence: activitySequence, sessionId: null, changeId: null,
        queues: [], interactions: [], permissionAttention: [], connectionStates: {},
        definition: { sessionRevision: 0, changeRevision: 0 }, activity: activitySnapshot() };
    }
    return {
      items: [],
      nextCursor: null,
      matchedCount: 0,
      totalCount: 0,
      version: "fixture",
    };
  },
  { shouldMockEvents: true },
);
const parent = agentSessionFixture({
  adapter: "codex",
  id: "parent",
  projectId: "project",
  sessionSpace: "guide",
  subject: null,
  status: "connected",
  title: "Parent",
});
const other = { ...parent, id: "other", title: "Other" };
const child = (n: number): AgentSession => ({
  ...parent,
  id: "child-" + n,
  parentSessionId: "parent",
  delegatedFromTurnId: "turn-1",
  delegatedTask: "Task " + n,
  delegatedOrder: n,
  title: "Task " + n,
});
function App() {
  const [sessions, setSessions] = useState([parent, other]);
  const [selected, setSelected] = useState("parent");
  const [viewed, setViewed] = useState<string | null>(null);
  window.addChildren = (count) =>
    setSessions((current) => [
      ...current,
      ...Array.from({ length: count }, (_, index) =>
        child(
          current.filter((item) => item.parentSessionId).length + index + 1,
        ),
      ),
    ]);
  window.updateChild = () =>
    setSessions((current) =>
      current.map((item) =>
        item.id === "child-1" ? { ...item, lastError: "A diagnostic" } : item,
      ),
    );
  window.setChildRunning = running => {
    if (running) activeSessions.add("child-1");
    else activeSessions.delete("child-1");
    publishActivity();
  };
  window.selection = () => ({ selected, viewed });
  const noop = () => {};
  return (
    <div
      className="board-shell"
      style={{ display: "flex", width: 300, height: 400 }}
    >
      <ProjectSessionRail
        projectId="project"
        activeSpace="guide"
        behaviorSpace={null}
        sessions={sessions}
        initializedSessions={sessions}
        behaviorSessions={[]}
        selectedChangeId={null}
        connectedSessionId={selected}
        viewedSubagentId={viewed}
        completionReminders={new Set(["parent", "child-1"])}
        changeOrder={[]}
        sessionOrder={{ project: ["parent", "other"] }}
        collapsedChanges={{}}
        expandedChanges={{}}
        t={locales["en-US"]}
        intentReady={() => true}
        agentConfigurationRequired={false}
        onConfigureAgent={noop}
        openPendingOverallSession={noop}
        openPendingBehaviorSession={noop}
        openNewSession={noop}
        selectBehaviorSession={noop}
        selectOverallSession={(_space, id) => { setSelected(id); setViewed(null); }}
        selectProjectSession={(id) => {
          setSelected(id);
          setViewed(null);
        }}
        selectSubagent={(session) => {
          setSelected(session.parentSessionId ?? "parent");
          setViewed(session.id);
        }}
        selectRailChange={noop}
        selectRailSession={noop}
        toggleCollapsed={noop}
        toggleExpanded={noop}
        startChangeDrag={noop}
        startSessionDrag={noop}
        enterChangeDrag={noop}
        enterSessionDrag={noop}
        dropChange={noop}
        dropSession={noop}
        endDrag={noop}
        startNewSessionPointer={noop}
        moveNewSessionPointer={noop}
        finishNewSessionPointer={noop}
        cancelNewSessionPointer={noop}
      />
    </div>
  );
}
return render(<App />, { container });
}
