import type { AgentMessageUpdate } from "../../../types/session";

type PartChange = AgentMessageUpdate["parts"][number];

export function mergeAgentMessageUpdates(updates: readonly AgentMessageUpdate[]): AgentMessageUpdate[] {
  const folded: AgentMessageUpdate[] = [];
  for (const update of updates) {
    const previous = folded.at(-1);
    if (previous && canFold(previous, update)) folded[folded.length - 1] = fold(previous, update);
    else folded.push(update);
  }
  return folded;
}

function canFold(previous: AgentMessageUpdate, next: AgentMessageUpdate): boolean {
  return previous.sessionId === next.sessionId
    && previous.streamSessionId === next.streamSessionId
    && previous.eventId === next.eventId
    && previous.historySnapshotGeneration === next.historySnapshotGeneration
    && next.revision === previous.revision + 1
    && !previous.contentRanges?.length
    && !next.contentRanges?.length
    && next.parts.every(change => !change.part.displayRanges?.text
      && change.index >= 0 && change.index < next.partCount);
}

function fold(previous: AgentMessageUpdate, next: AgentMessageUpdate): AgentMessageUpdate {
  const byIndex = new Map<number, PartChange>();
  for (const change of previous.parts) byIndex.set(change.index, change);
  for (const change of next.parts) {
    const existing = byIndex.get(change.index);
    if (!existing) { byIndex.set(change.index, change); continue; }
    if (change.appendText && existing.part.id === change.part.id) {
      byIndex.set(change.index, {
        index: change.index,
        part: { ...change.part, text: existing.part.text + change.part.text },
        appendText: existing.appendText,
      });
    } else {
      byIndex.set(change.index, change);
    }
  }
  for (const index of byIndex.keys()) if (index >= next.partCount) byIndex.delete(index);
  const { contextPreparation: _discard, internalRetry: _discardRetry, ...rest } = next;
  const providerTurns = next.providerTurns ?? previous.providerTurns;
  return {
    ...rest,
    ...(providerTurns === undefined ? {} : { providerTurns }),
    ...((next.providerDurationMs === undefined && previous.providerDurationMs === undefined) ? {}
      : { providerDurationMs: next.providerDurationMs === undefined ? previous.providerDurationMs : next.providerDurationMs }),
    parts: [...byIndex.values()].sort((left, right) => left.index - right.index),
    contextPreparation: next.contextPreparation ?? null,
    internalRetry: next.internalRetry ?? null,
  };
}
