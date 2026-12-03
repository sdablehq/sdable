import { createContext, useContext, useMemo, useSyncExternalStore, type ReactNode } from "react";
import { readAgentContent } from "../../lib/desktop";
import type { AgentContentRangeRef } from "../../types/session";
import type { Locale } from "../../i18n/locales";
import { contentReadIdentity, contentReadTarget } from "./autoRead";
import { originalContentRange } from "./textBoundaries";

function textSource(sessionId: string | undefined, range: AgentContentRangeRef, prefix: string) {
  let snapshot = { text: prefix, offset: range.inlineBytes < range.totalBytes ? range.inlineBytes : null as number | null };
  const listeners = new Set<() => void>();
  return {
    snapshot: () => snapshot,
    subscribe: (listener: () => void) => { listeners.add(listener); return () => { listeners.delete(listener); }; },
    async read(locale: Locale): Promise<boolean> {
      const zh = locale === "zh-CN";
      if (!sessionId) throw new Error(zh ? "当前会话不可用，无法读取完整内容" : "The full content is unavailable for this conversation");
      const position = snapshot.offset;
      if (position === null) return false;
      const chunk = await readAgentContent(sessionId, range.eventId, range, position, 64 * 1024);
      if (chunk.sessionId !== sessionId || chunk.eventId !== range.eventId || chunk.field !== range.field
        || (chunk.partId ?? null) !== (range.partId ?? null) || (chunk.index ?? null) !== (range.index ?? null)
        || chunk.offset !== position) throw new Error(zh ? "内容范围身份已变化" : "The content range identity changed");
      if (chunk.historySnapshotGeneration !== range.historySnapshotGeneration) {
        throw new Error(zh ? "历史版本已变化，等待自动重读" : "The history version changed; waiting to read again");
      }
      if (chunk.revision !== range.revision) throw new Error(zh ? "内容版本已变化，等待自动重读" : "The content version changed; waiting to read again");
      snapshot = { text: snapshot.text + chunk.value, offset: chunk.nextOffset };
      for (const listener of listeners) listener();
      return chunk.nextOffset !== null;
    },
  };
}

type TextSource = ReturnType<typeof textSource>;
type SourcesByTarget = Map<string, { identity: string; source: TextSource }>;
const Sources = createContext<SourcesByTarget | null>(null);

export function OriginalTextSources({ sessionId, children }: {
  sessionId: string | undefined; children: ReactNode;
}) {
  const sources = useMemo<SourcesByTarget>(() => new Map(), [sessionId]);
  return <Sources.Provider value={sources}>{children}</Sources.Provider>;
}

export function useTextRangeSource(sessionId: string | undefined, range: AgentContentRangeRef, prefix: string, locale: Locale) {
  const shared = useContext(Sources);
  const sources = range.field === "text" && range.partId ? shared : null;
  const identity = contentReadIdentity(sessionId, range);
  const source = useMemo(() => {
    const original = originalContentRange(range, prefix);
    const target = contentReadTarget(sessionId, original.range);
    const previous = sources?.get(target);
    if (previous?.identity === identity) return previous.source;
    const source = textSource(sessionId, original.range, original.prefix);
    sources?.set(target, { identity, source });
    return source;
  }, [identity, sources]);
  const snapshot = useSyncExternalStore(source.subscribe, source.snapshot, source.snapshot);
  return { ...snapshot, read: () => source.read(locale) };
}
