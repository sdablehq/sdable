import { listen } from "../../lib/events";
import type { WorkspaceStore } from "../../state/workspace/workspaceStore";
import type { AgentTurnStartedPayload } from "../../types/session";
import { promoteRailSessionOrder, restoreChatRailLayout, saveChatRailLayout } from "./sessionRailPresentation";

type RunOrder = Map<string, number>;

const observations = new WeakMap<WorkspaceStore, Map<string, RunOrder>>();

function projectRunOrder(workspace: WorkspaceStore, projectId: string): RunOrder {
  let projects = observations.get(workspace);
  if (!projects) { projects = new Map(); observations.set(workspace, projects); }
  let order = projects.get(projectId);
  if (!order) { order = new Map(); projects.set(projectId, order); }
  return order;
}

export function subscribeProjectDiscussionRailOrder(
  workspace: WorkspaceStore,
  onError: (error: unknown) => void,
) {
  let active = true;
  let unlisten: (() => void) | undefined;

  void listen<AgentTurnStartedPayload>("sdable-agent-turn-started", ({ payload }) => {
    if (!active) return;
    const { session } = payload;
    if (session.sessionSpace !== "changes" || session.subject !== null
      || session.parentSessionId || session.status === "archived") return;
    const runs = projectRunOrder(workspace, session.projectId);
    const previous = runs.get(session.id);
    if (previous !== undefined && payload.startedAtMs <= previous) return;
    runs.set(session.id, payload.startedAtMs);
    restoreChatRailLayout(workspace, session.projectId);
    const layout = workspace.read(session.projectId);
    const order = promoteRailSessionOrder(layout.chatRailSessionOrder, "project", session.id);
    const ids = order.project!;
    const afterNewer = ids.reduce((last, id, index) => (runs.get(id) ?? -Infinity) > payload.startedAtMs ? index : last, -1);
    if (afterNewer > 0) {
      order.project = [...ids.slice(1, afterNewer + 1), session.id, ...ids.slice(afterNewer + 1)];
    }
    workspace.orderRailSessions(session.projectId, order);
    saveChatRailLayout(session.projectId, { changes: layout.chatRailChangeOrder, sessions: order });
  }).then(dispose => { if (active) unlisten = dispose; else dispose(); })
    .catch(error => { if (active) onError(error); });

  return () => { active = false; unlisten?.(); };
}
