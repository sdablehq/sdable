import { decideDefinitionRevision } from "../../lib/definitionRevision";
import { presentAction, updateDefinitionPresentation } from "../actions/actionPresentation";
import { useEffect, useMemo, useState } from "react";
import { useStore } from "zustand";
import { processSessionInteraction, respondAgentInteraction } from "../../lib/desktop";
import { useProjectScope } from "../../state/project/useProjectStore";
import type { ProjectStore } from "../../state/project/projectStore";
import { runSessionRequest, settleSessionRequest, updateSessionData, type SessionData } from "../../state/project/sessionState";
import { refreshSessionRealtime, retainSessionRealtime, type SessionRealtimeScope } from "../../state/project/sessionRealtime";
import { refreshPermissionAttention } from "./permissionAttention";
import type { AgentInteractionRequest, AgentInteractionResponse } from "../../types/agentInteraction";
import type { SessionEvent } from "../../types/session";
import type { SessionRealtimeSnapshot } from "../../types/sessionRealtime";
import type { Locale } from "../../i18n/locales";

export type InteractionDraft = { choices?: Record<string, number>; custom?: Record<string, string>; values?: Record<string, string>; expanded?: boolean; collapsed?: boolean };
export type InteractionReaderProps = {
  sessionId?: string | undefined; projectId?: string | undefined; changeId?: string | undefined;
  locale: Locale; active?: boolean | undefined;
  onResponseRecorded?: ((sessionId: string, event: SessionEvent) => void) | undefined;
};

const readOrders = new WeakMap<ProjectStore, { next: number; revisions: Map<string, number> }>();
const terminalInteractions = new WeakMap<ProjectStore, Set<string>>();
const interactionConsumers = new WeakMap<ProjectStore, Map<string, number>>();
const emptyQuery = { ids: [] as string[], error: null as unknown };

function terminals(project: ProjectStore) {
  let values = terminalInteractions.get(project);
  if (!values) { values = new Set(); terminalInteractions.set(project, values); }
  return values;
}
function order(project: ProjectStore) {
  let values = readOrders.get(project);
  if (!values) { values = { next: 0, revisions: new Map() }; readOrders.set(project, values); }
  return values;
}

function releaseUnusedInteractions(state: SessionData): SessionData {
  const used = new Set(Object.values(state.interactionQueries).flatMap(query => query.ids));
  const retained = (id: string) => used.has(id) || state.interactionOperations[id]?.busy;
  return { ...state,
    interactions: Object.fromEntries(Object.entries(state.interactions).filter(([id]) => retained(id))),
    interactionResponses: Object.fromEntries(Object.entries(state.interactionResponses).filter(([id]) => retained(id))),
    interactionOperations: Object.fromEntries(Object.entries(state.interactionOperations).filter(([id]) => retained(id))),
  };
}

function publishError(project: ProjectStore, key: string, error: unknown) {
  updateSessionData(project, state => ({ ...state,
    interactionQueries: { ...state.interactionQueries, [key]: { ids: state.interactionQueries[key]?.ids ?? [], error } },
  }));
}

function applyItems(project: ProjectStore, key: string, incoming: readonly AgentInteractionRequest[], authoritative: boolean) {
  const readOrder = order(project);
  const serial = ++readOrder.next;
  const terminal = terminals(project);
  updateSessionData(project, state => {
    const interactions = { ...state.interactions };
    const accepted = new Set<string>();
    for (const candidate of incoming) {
      if (candidate.projectId && candidate.projectId !== project.projectId) continue;
      if (candidate.expired) {
        terminal.add(candidate.requestId);
        delete interactions[candidate.requestId];
        continue;
      }
      if (terminal.has(candidate.requestId) && !candidate.processed) {
        if (candidate.projectId) accepted.add(candidate.requestId);
        continue;
      }
      accepted.add(candidate.requestId);
      let item = candidate;
      const old = interactions[item.requestId];
      if (item.payload.kind === "definitionRevision") {
        const sameFingerprint = old?.payload.kind === "definitionRevision" && old.payload.arguments.proposalFingerprint === item.payload.arguments.proposalFingerprint;
        if (sameFingerprint) {
          const priorRevision = old.definitionProposal?.observedChangeRevision;
          const nextRevision = item.definitionProposal?.observedChangeRevision;
          if (priorRevision !== undefined && nextRevision !== undefined && nextRevision < priorRevision) continue;
          if ((priorRevision === nextRevision || nextRevision === undefined) && serial < (readOrder.revisions.get(item.requestId) ?? 0)) continue;
          if (item.definitionProposal === undefined && old.definitionProposal !== undefined) {
            item = { ...item, definitionProposal: old.definitionProposal };
          }
          readOrder.revisions.set(item.requestId, serial);
        }
      }
      if (old && old.presentation === "blocker" && item.presentation === "modal") continue;
      const presentationChanged = !!old && old.presentation !== item.presentation;
      if (!old || old.revision < item.revision || old.revision === item.revision && (!old.processed || item.processed || presentationChanged)) {
        interactions[item.requestId] = item;
      }
      if (item.processed) terminal.add(item.requestId);
    }
    const current = state.interactionQueries[key] ?? emptyQuery;
    let ids = current.ids;
    if (authoritative) {
      ids = incoming
        .filter(item => (!item.projectId || item.projectId === project.projectId) && accepted.has(item.requestId))
        .map(item => item.requestId);
      ids = ids.filter(id => !terminal.has(id) || interactions[id]?.processed);
    } else {
      for (const item of incoming) {
        if (item.expired || item.processed && !item.projectId) ids = ids.filter(id => id !== item.requestId);
        else if (accepted.has(item.requestId) && !ids.includes(item.requestId)) ids = [...ids, item.requestId];
      }
    }
    return {
      ...state,
      interactions,
      interactionQueries: { ...state.interactionQueries, [key]: { ids, error: authoritative ? null : current.error } },
    };
  });
  updateSessionData(project, releaseUnusedInteractions);
}

function applySnapshot(project: ProjectStore, key: string, snapshot: SessionRealtimeSnapshot) {
  applyItems(project, key, snapshot.interactions, true);
}

function retainInteractions(project: ProjectStore, key: string, sessionId?: string, changeId?: string) {
  let consumers = interactionConsumers.get(project);
  if (!consumers) { consumers = new Map(); interactionConsumers.set(project, consumers); }
  consumers.set(key, (consumers.get(key) ?? 0) + 1);
  const scope: SessionRealtimeScope = { sessionId, changeId };
  const release = retainSessionRealtime(project, scope, `interactions:${key}`, {
    snapshot: snapshot => applySnapshot(project, key, snapshot),
    interaction: request => {
      if (request.payload.kind === "definitionRevision") {
        void refreshSessionRealtime(project, scope).catch(() => undefined);
        return;
      }
      applyItems(project, key, [request], false);
    },
    error: error => publishError(project, key, error),
  });
  let released = false;
  return () => {
    if (released) return;
    released = true;
    release();
    const remaining = (consumers.get(key) ?? 1) - 1;
    if (remaining > 0) { consumers.set(key, remaining); return; }
    consumers.delete(key);
    if (!consumers.size) interactionConsumers.delete(project);
    updateSessionData(project, state => {
      const interactionQueries = { ...state.interactionQueries }; delete interactionQueries[key];
      return releaseUnusedInteractions({ ...state, interactionQueries });
    });
  };
}

export function useAgentInteractions({ sessionId, projectId, changeId, locale, active = true, onResponseRecorded }: InteractionReaderProps) {
  const project = useProjectScope(projectId ?? null);
  const key = JSON.stringify([changeId ?? null, sessionId ?? null]);
  const query = useStore(project.store, state => state.sessions.interactionQueries[key] ?? emptyQuery);
  const loaded = useStore(project.store, state => Boolean(state.sessions.interactionQueries[key]));
  const records = useStore(project.store, state => state.sessions.interactions);
  const saved = useStore(project.store, state => state.sessions.interactionResponses);
  const operations = useStore(project.store, state => state.sessions.interactionOperations);
  const [draftState, setDraftState] = useState<{ key: string; drafts: Record<string, InteractionDraft> }>({ key, drafts: {} });
  const sourceKey = `${project.projectId}/${key}`;
  useEffect(() => active && (sessionId || changeId) ? retainInteractions(project, key, sessionId, changeId) : undefined,
    [project, key, active, sessionId, changeId]);
  const updateDraft = (id: string, patch: Partial<InteractionDraft>) => setDraftState(current => ({ key: sourceKey,
    drafts: { ...(current.key === sourceKey ? current.drafts : {}), [id]: { ...(current.key === sourceKey ? current.drafts[id] : {}), ...patch } },
  }));
  async function respond(request: AgentInteractionRequest, response: AgentInteractionResponse | null, continueSession = false) {
    if (request.projectId && request.projectId !== project.projectId) throw new Error("Interaction belongs to another Project");
    const identity = `interaction:${request.requestId}`;
    return runSessionRequest(project, identity, async () => {
      const publish = (busy: boolean, error: unknown) => updateSessionData(project, state => ({ ...state,
        interactionOperations: { ...state.interactionOperations, [request.requestId]: { busy, error } },
      }));
      publish(true, null);
      const adopt = request.payload.kind === "definitionRevision" && request.projectId
        && response && "action" in response && response.action === "accept";
      const proposal = request.payload.kind === "definitionRevision" ? request.payload.arguments : null;
      const owner = request.definitionProposal?.changeId ?? changeId;
      const commandId = `definition-decision:${owner}:${proposal?.proposalRevision}:accept`;
      if (adopt && proposal && owner) presentAction({ projectId: project.projectId, changeId: owner, commandId,
        definition: { kind: "revision", requestId: commandId, revision: proposal.proposalRevision, planId: proposal.planId, versionId: proposal.versionId, busy: true } });
      try {
        const continueDraft = proposal && continueSession && response === null && request.definitionProposal?.canContinueDraft;
        if (proposal && !continueDraft) {
          if (!owner || !response || !("action" in response) || response.content != null || continueSession) throw new Error("An exact Definition decision is required");
          await decideDefinitionRevision(project.projectId, owner, proposal.proposalRevision, proposal.proposalFingerprint, response.action, proposal.planId, proposal.versionId);
          updateSessionData(project, state => ({ ...state,
            interactions: { ...state.interactions, [request.requestId]: { ...request, processed: true } },
            interactionResponses: { ...state.interactionResponses, [request.requestId]: response },
          }));
          if (adopt) updateDefinitionPresentation(project.projectId, commandId, { kind: "revision", requestId: commandId,
            revision: proposal.proposalRevision, planId: proposal.planId, versionId: proposal.versionId, busy: false, readOnOpen: true });
        } else if (request.projectId) {
          const result = await processSessionInteraction(request.projectId, request.requestId, response, continueSession, locale);
          updateSessionData(project, state => ({ ...state,
            interactions: { ...state.interactions, [request.requestId]: { ...(state.interactions[request.requestId] ?? request), processed: result.processed, continuation: result.continuation,
              ...(result.processed && result.sourceSessionId === request.sessionId && result.event?.eventId === `user-input:${request.requestId}` && result.event.parts[0]?.kind === "text" ? { historyText: result.event.parts[0].text } : {}) } },
            interactionResponses: response ? { ...state.interactionResponses, [request.requestId]: response } : state.interactionResponses,
          }));
          if (result.event && result.sourceSessionId) onResponseRecorded?.(result.sourceSessionId, result.event);
        } else if (response && sessionId) {
          const event = await respondAgentInteraction(sessionId, request.requestId, response);
          updateSessionData(project, state => ({ ...state,
            interactionQueries: Object.fromEntries(Object.entries(state.interactionQueries).map(([identity, query]) =>
              [identity, { ...query, ids: query.ids.filter(id => id !== request.requestId) }])),
          }));
          if (event) onResponseRecorded?.(request.sessionId, event);
        }
        terminals(project).add(request.requestId);
        publish(false, null);
        void refreshPermissionAttention().catch(() => undefined);
      } catch (error) {
        if (adopt && proposal) updateDefinitionPresentation(project.projectId, commandId, { kind: "revision", requestId: commandId, revision: proposal.proposalRevision, planId: proposal.planId, versionId: proposal.versionId, busy: false, error });
        publish(false, error);
        throw error;
      }
      finally {
        void refreshSessionRealtime(project, { sessionId, changeId }).catch(() => undefined);
        updateSessionData(project, releaseUnusedInteractions);
        settleSessionRequest(project, identity);
      }
    });
  }
  const requests = useMemo(() => active ? query.ids.flatMap(id => records[id] ? [records[id]] : []) : [], [active, query.ids, records]);
  useEffect(() => {
    if (!loaded || query.error) return;
    setDraftState(current => {
      if (current.key !== sourceKey) return current;
      const ids = Object.keys(current.drafts);
      const retained = ids.filter(id => !terminals(project).has(id));
      return retained.length === ids.length ? current : {
        key: sourceKey,
        drafts: Object.fromEntries(retained.map(id => [id, current.drafts[id]!])),
      };
    });
  }, [loaded, project, query.error, requests, sourceKey]);
  return {
    requests, error: query.error, loaded,
    refresh: () => refreshSessionRealtime(project, { sessionId, changeId }),
    draft: (id: string): InteractionDraft => draftState.key === sourceKey ? draftState.drafts[id] ?? {} : {}, updateDraft,
    saved: (id: string) => saved[id], failure: (id: string) => operations[id]?.error ?? null,
    busy: (id: string) => operations[id]?.busy ?? false, respond,
  };
}
export type InteractionReader = ReturnType<typeof useAgentInteractions>;

export function interactionBelongsToSession(request: AgentInteractionRequest, sessionId: string | undefined, subagentTitles?: Record<string, string>): boolean {
  if (request.payload.kind === "permission") return (request.parentSessionId ?? request.sessionId) === sessionId;
  return request.sessionId === sessionId || Boolean(subagentTitles?.[request.sessionId]);
}
