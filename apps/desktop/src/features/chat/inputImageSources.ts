import { useEffect, useRef, useState } from "react";
import type { AgentContentRangeRef } from "../../types/session";
import { readFullValue } from "../projects/history/messageRanges";
import { contentReadIdentity, useAutoRead } from "./autoRead";

export function inlineImageSourceIndexes(total: number, ranges: readonly AgentContentRangeRef[]) {
  const ranged = new Set(ranges.map(range => range.index ?? -1));
  return Array.from({ length: total }, (_, index) => index).filter(index => !ranged.has(index));
}

export function useInputImageSources({ sessionId, ranges }: {
  sessionId: string | undefined;
  ranges: readonly AgentContentRangeRef[];
}) {
  const identity = JSON.stringify([sessionId ?? "", ranges.map(range => contentReadIdentity(sessionId, range))]);
  const [loaded, setLoaded] = useState<Map<number, string> | null>(ranges.length ? null : new Map());
  const rangesRef = useRef(ranges);
  rangesRef.current = ranges;
  const identityLive = useRef(identity);
  identityLive.current = identity;

  useEffect(() => { setLoaded(ranges.length ? null : new Map()); }, [identity]);

  const read = async (): Promise<boolean> => {
    if (!sessionId) throw new Error("Image source unavailable");
    const startedAt = identity;
    const next = new Map<number, string>();
    for (const range of rangesRef.current) {
      const index = range.index ?? next.size;
      next.set(index, await readFullValue(sessionId, range.eventId, range));
      if (identityLive.current !== startedAt) return false;
    }
    if (identityLive.current !== startedAt) return false;
    setLoaded(next);
    return false;
  };

  const auto = useAutoRead({
    identity,
    enabled: Boolean(sessionId) && ranges.length > 0 && loaded === null,
    read,
  });
  return { loaded, auto };
}
