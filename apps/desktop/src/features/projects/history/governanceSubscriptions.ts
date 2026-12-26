import { subscribeProjectionSignals } from "../../../actions/subscriptions";
import { hasBoundChange } from "../../../lib/sessionScope";
import { retainSessionDefinition } from "../../../state/project/sessionRealtime";
import { publishHistory } from "../../../state/project/sessionState";
import { listen } from "../../../lib/events";
import type { ProjectStore } from "../../../state/project/projectStore";
import type { DefinitionMaterialPublication, SessionRealtimeEvent } from "../../../types/sessionRealtime";
import { historyOwnerCurrent, recordSubscriptionFailure, type HistoryRuntime } from "./historyReader";
import { readOrdinaryGovernance } from "./ordinaryGovernanceReader";

export function subscribeHistoryGovernance(project: ProjectStore, owner: HistoryRuntime) {
  let active = true;
  const session = owner.argsRef.current.session;
  const onDemandMaterials = !hasBoundChange(session);
  const stops: Array<() => void> = [];
  const refresh = (requalify = false) => {
    if (!active || !owner.users || !historyOwnerCurrent(project, owner)) return;
    if (requalify) owner.materialQualify = true;
    owner.governanceRevision += 1;
    owner.materialDirty = true;
    if (!owner.materialConsumers && !hasBoundChange(owner.argsRef.current.session)) {
      publishHistory(project, owner.key, current => current.materialRead.loaded
        ? { ...current, materialRead: { ...current.materialRead, loaded: false } } : current, owner.initialSnapshot);
      return;
    }
    void owner.readMaterials.current();
  };
  const refreshOrdinary = () => {
    if (active) void readOrdinaryGovernance(project, owner);
  };
  stops.push(subscribeProjectionSignals(signal => {
    const session = owner.argsRef.current.session;
    if (!session || signal.reason !== "visibility" || signal.projectId && signal.projectId !== session.projectId) return;
    // A discussion without a Change has no plan reader to recover missed interaction events.
    if (session.sessionSpace !== "changes" && !owner.materialConsumers) refreshOrdinary();
    refresh();
  }));
  const install = async (request: Promise<() => void>) => {
    try {
      const stop = await request;
      if (!active || owner.retired || !owner.users) stop();
      else stops.push(stop);
    } catch (reason) {
      if (active) recordSubscriptionFailure(project, owner, reason);
    }
  };
  if (session && onDemandMaterials) {
    let initial = true;
    stops.push(retainSessionDefinition(project, session.id, "history-definition", (_epoch, revision, missed, publication) => {
      const bootstrap = initial && !publication && revision === 0;
      initial = false;
      const generationOnly = publication?.cause === "planPreparation" || publication?.cause === "planGeneration";
      if (!bootstrap && (missed || !generationOnly)) refresh(missed || publication?.cause === "projectPlanChanged");
    }, reason => recordSubscriptionFailure(project, owner, reason)));
  }
  void install(listen<SessionRealtimeEvent & { payload: DefinitionMaterialPublication | { sessionId: string } }>("sdable-session-realtime", ({ payload }) => {
    if (payload.kind !== "definition" && payload.kind !== "interaction") return;
    const session = owner.argsRef.current.session;
    if (!session || payload.projectId !== session.projectId) return;
    const changeId = session.subject?.kind === "change" ? session.subject.changeId : null;
    if (payload.kind === "interaction") {
      const source = payload.payload && typeof payload.payload === "object" && "sessionId" in payload.payload
        ? payload.payload.sessionId : payload.sessionId;
      if (source !== session.id) return;
      refreshOrdinary();
      return;
    } else if (payload.sessionId !== session.id
      && (payload.sessionId !== null || !changeId || payload.changeId !== changeId)) return;
    if (onDemandMaterials) return;
    const publication = payload.payload;
    refresh(!!publication && "cause" in publication && publication.cause === "projectPlanChanged");
  }));
  void install(listen<{ parentSessionId: string; sessionId: string }>("sdable-subagent-updated", ({ payload }) => {
    const session = owner.argsRef.current.session;
    if (session && (payload.parentSessionId === session.id || payload.sessionId === session.id)) refreshOrdinary();
  }));
  return () => { active = false; for (const stop of stops.splice(0)) stop(); };
}
