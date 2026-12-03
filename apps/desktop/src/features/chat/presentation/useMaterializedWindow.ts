import { useCallback, useMemo, useRef, useState, type RefObject } from "react";
import type { SessionEvent } from "../../../types/session";
import type { SessionPresentationIndex } from "./sessionIndex";
import { presentationWorkMetrics } from "./workMetrics";
import { toThreadMessage } from "./threadMessage";
import type { ChatViewState } from "./viewState";

type Converted = ReturnType<typeof toThreadMessage>;
const RETAINED_MESSAGES = 64;

export function useMaterializedWindow(events: SessionEvent[], scope: object, view: ChatViewState,
  index: RefObject<SessionPresentationIndex<Converted> | null>, decorationOwner?: string | null, decorationVersion?: string | null) {
  const [selection, setSelection] = useState<{ scope: object; ids: ReadonlySet<string> } | null>(null);
  const wrappers = useRef(new WeakMap<SessionEvent, SessionEvent>());
  const directory = index.current!.messageDirectory;
  const initial = useMemo<ReadonlySet<string>>(() => {
    const anchorId = !view.following ? view.anchor?.messageId : undefined;
    const id = anchorId && directory.positions.has(anchorId) ? anchorId : directory.ids.at(-1);
    return id === undefined ? new Set() : new Set([id]);
  }, [directory, scope, view]);
  const initialRef = useRef(initial);
  initialRef.current = initial;
  const lastEvent = directory.ids.at(-1);
  const selected = useMemo(() => {
    if (selection?.scope !== scope) return initial;
    if (view.following && lastEvent && !selection.ids.has(lastEvent)) {
      return new Set([...selection.ids, ...initial].slice(-RETAINED_MESSAGES));
    }
    return selection.ids;
  }, [selection, scope, initial, lastEvent, view, view.following]);
  const visible = useMemo(() => {
    if (!directory.displayedBodyIds.size) return selected;
    const ids = new Set(selected);
    for (const id of selected) {
      let position = directory.positions.get(id) ?? 0;
      while (position > 0 && ids.size - selected.size < RETAINED_MESSAGES) {
        const preceding = directory.ids[--position];
        if (preceding === undefined || ids.has(preceding) || !directory.displayedBodyIds.has(preceding)) break;
        ids.add(preceding);
      }
    }
    return ids.size === selected.size ? selected : ids;
  }, [selected, directory]);
  const contentVersion = index.current?.contentVersion ?? 0;
  const decoration = useRef<{ owner: string | null | undefined; version: string | null | undefined } | null>(null);
  const messages = useMemo(() => {
    const updateDecoration = decoration.current?.owner !== decorationOwner || decoration.current?.version !== decorationVersion;
    const rows = [...visible].filter(id => directory.positions.has(id))
      .sort((a, b) => directory.positions.get(a)! - directory.positions.get(b)!)
      .flatMap(id => {
        presentationWorkMetrics.materializedLookupVisits += 1;
        const event = index.current?.messageById.get(id);
        if (!event) return [];
        let wrapped = wrappers.current.get(event);
        if (!wrapped || (updateDecoration && id === decorationOwner)) {
          presentationWorkMetrics.materializedEventVisits += 1;
          wrapped = { ...event }; wrappers.current.set(event, wrapped);
        }
        return [wrapped];
      });
    decoration.current = { owner: decorationOwner, version: decorationVersion };
    return new Proxy(rows, { get(array, key, receiver) {
      if (typeof key === "string" && /^(0|[1-9]\d*)$/.test(key)) presentationWorkMetrics.sdkInputSlotsRead += 1;
      return Reflect.get(array, key, receiver);
    } });
  }, [events, directory, visible, contentVersion, decorationOwner, decorationVersion]);
  const convert = useCallback((event: SessionEvent) => {
    const message = index.current!.message(event);
    if (message.role !== "assistant") return message;
    return { ...message, status: index.current!.isMessageRunning(event.eventId)
      ? { type: "running" as const } : { type: "complete" as const, reason: "stop" as const } };
  }, [index]);
  const select = useCallback((ids: readonly string[]) => {
    const messageIds = ids.filter(id => index.current?.messageById.has(id));
    if (messageIds.length === 0) return;
    setSelection(previous => {
      if (previous?.scope === scope && messageIds.every(id => previous.ids.has(id))) return previous;
      const next = new Set(previous?.scope === scope ? previous.ids : initialRef.current);
      for (const id of messageIds) { next.delete(id); next.add(id); }
      const current = new Set(messageIds);
      for (const id of next) {
        if (next.size <= Math.max(RETAINED_MESSAGES, messageIds.length)) break;
        if (!current.has(id)) next.delete(id);
      }
      return { scope, ids: next };
    });
  }, [scope, index]);
  return { messages, convert, select, visible, displayIds: directory.ids, displayedBodyIds: directory.displayedBodyIds };
}
