import { useCallback, useMemo, useState } from "react";
import type { AgentTurn, SessionEvent } from "../../types/session";
import type { Locale, locales } from "../../i18n/locales";
import { TurnEntryHeader } from "./TurnEntryHeader";
import { isTurnTimeLive } from "./turnTimePresentation";
import { processRegion } from "./presentation/processRegion";
import { processRowId } from "./AssistantProcessParts";
import type { SessionPresentationIndex } from "./presentation/sessionIndex";
import { setViewChoice, type ChatViewState } from "./presentation/viewState";

export function useTurnEntryHeaders<T>({ sessionId, turns, turn, activeTurn, activeTurnId, activeOwner, activeEvent,
  visibleRunLabel, presentation, activityCopy, activityDisclosureScope }: {
  sessionId: string | undefined;
  turns: readonly AgentTurn[];
  turn: AgentTurn | null;
  activeTurn: AgentTurn | null;
  activeTurnId: string | null;
  activeOwner: string | null;
  activeEvent: SessionEvent | undefined;
  visibleRunLabel: string | null;
  presentation: SessionPresentationIndex<T>;
  activityCopy: (typeof locales)[Locale];
  activityDisclosureScope: ChatViewState;
}) {
  const [processRevision, setProcessRevision] = useState(0);
  const setProcessExpanded = (id: string, expanded: boolean) => {
    setViewChoice(activityDisclosureScope.processes, id, expanded);
    setProcessRevision(revision => revision + 1);
  };
  const turnsById = useMemo(() => new Map(turns.map(item => [item.id, item])), [turns]);
  const inputFor = useCallback((turnId: string) => {
    const id = `user:${turnId}`;
    const event = presentation.sourceEvent(id);
    return event && !event.steeringBoundary && presentation.messageById.has(id) ? id : null;
  }, [presentation]);
  const activeInput = activeTurnId ? inputFor(activeTurnId) : null;
  const renderAfter = useCallback((id: string) => {
    if (!id.startsWith("user:")) return null;
    const turnId = id.slice(5);
    const known = turn?.id === turnId ? turn : turnsById.get(turnId) ?? null;
    if ((!known && turnId !== activeTurnId) || inputFor(turnId) !== id) return null;
    const ownerId = known?.eventId ?? `assistant:${turnId}`;
    const owner = presentation.sourceEvent(ownerId);
    const segments = presentation.segmentsForOwner(ownerId);
    const first = segments.find(item => item.kind === "assistantMessage");
    const processId = `${known?.id ?? ""}\u0000${first?.presentationRegionId ?? ownerId}`;
    const region = first ? processRegion(first, ownerId, segments, id => presentation.projection(id)) : null;
    const processIds = region?.ids;
    const process = processIds?.size && first ? {
      controls: [...processIds].map(id => processRowId(first.presentationRegionId ?? ownerId, id)).join(" "),
      toolVisible: presentation.projection(first.eventId)?.groups.some(group => group.kind !== "part" || group.part.kind === "toolCall") ?? false,
      expanded: activityDisclosureScope.processes.get(processId) ?? false,
      toggle: () => {
        setProcessExpanded(processId, !activityDisclosureScope.processes.get(processId));
      },
    } : undefined;
    return <TurnEntryHeader sessionId={sessionId} id={turnId} ownerId={ownerId} owner={owner} segments={segments} turn={known} afterInput
      status={turnId === activeTurnId ? visibleRunLabel : null} copy={activityCopy} process={process} />;
  }, [sessionId, turnsById, turn, activeTurnId, activeEvent, inputFor, visibleRunLabel, presentation, presentation.messageRenderVersion, presentation.contentVersion, activityCopy, activityDisclosureScope, processRevision]);
  const awaitingOutput = !activeEvent?.parts.length && !activeEvent?.content && !activeEvent?.contentRange;
  const liveTimeRow = !activeInput && awaitingOutput && (visibleRunLabel !== null || isTurnTimeLive(activeTurn)) ? {
    key: `turn-time:${activeTurnId ?? "local-submission"}`,
    beforeId: activeEvent ? presentation.firstMessageId(activeEvent.eventId) ?? null : null,
    content: <TurnEntryHeader sessionId={sessionId} id={activeTurnId ?? "local-submission"} ownerId={activeOwner} owner={activeEvent}
      segments={activeOwner ? presentation.segmentsForOwner(activeOwner) : []} turn={activeTurn} status={visibleRunLabel} copy={activityCopy} />,
  } : undefined;
  return { inputFor, activeInput, renderAfter, liveTimeRow, processRevision, setProcessExpanded };
}
