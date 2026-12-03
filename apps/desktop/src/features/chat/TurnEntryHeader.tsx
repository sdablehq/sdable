import type { AgentTurn, SessionEvent } from "../../types/session";
import type { Locale, locales } from "../../i18n/locales";
import { TurnTimeBlock } from "./AssistantTurnTime";
import type { TimelineEvent } from "./interactionTimeline";
import { coreTurnEntryTiming, showTurnTime, firstProjectedNativeTurn, isTurnTimeLive, turnTimeForSegment, settledTurnSeconds, runningTurnStartMs } from "./turnTimePresentation";
import { messageHasFinalAnswer } from "../projects/history/projectionIndex";
import type { ProcessControl } from "./AssistantProcessParts";

export function TurnEntryHeader({ id, sessionId, ownerId, owner, segments, turn, status, copy, process, afterInput = false }: {
  id: string;
  sessionId: string | undefined;
  ownerId: string | null;
  owner: SessionEvent | undefined;
  segments: readonly TimelineEvent[];
  turn: AgentTurn | null;
  status: string | null;
  afterInput?: boolean;
  copy: (typeof locales)[Locale];
  process?: (ProcessControl & { toolVisible: boolean }) | undefined;
}) {
  const last = segments.at(-1);
  const native = firstProjectedNativeTurn(owner, segments);
  const start = runningTurnStartMs(sessionId, turn, owner, native);
  const sdableSeconds = coreTurnEntryTiming(sessionId, turn, owner, segments)?.durationSeconds;
  const settledSeconds = sdableSeconds ?? settledTurnSeconds(native) ?? (last ? turnTimeForSegment(owner, last, segments).promptSeconds : null);
  const nativeOpen = !native || native.completedAtMs === null && native.durationMs === null;
  const live = Boolean(start !== null && isTurnTimeLive(turn) && nativeOpen && settledSeconds === null);
  return <div className="assistant-message assistant-message--assistant assistant-message--turn-time" data-turn-header={id}
    data-turn-header-position={afterInput ? "after-input" : undefined} data-turn-output={process?.toolVisible ? ownerId ?? undefined : undefined}>
    <TurnTimeBlock showTime={showTurnTime(owner, native, turn)} startedAtMs={start} live={live} unknown={Boolean(turn && owner && messageHasFinalAnswer(owner.parts))}
      settledSeconds={settledSeconds}
      statusLabel={status} runningLabel={copy.agentWorkingFor} settledLabel={copy.agentTurnDuration}
      processLabel={process ? copy.agentActivityProcess : undefined} processControl={process} toolVisible={process?.toolVisible ?? false} />
  </div>;
}
