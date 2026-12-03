import { MessageRows } from "./presentation/messageRows";
import { ThreadPrimitive, unstable_useThreadMessageIds, useAuiState } from "@assistant-ui/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Component, Fragment, createContext, memo, useCallback, useContext, useEffect, useImperativeHandle, useLayoutEffect, useMemo, useRef, useState, type ComponentProps, type ReactNode, type RefObject } from "react";
import { presentationWorkMetrics } from "./presentation/workMetrics.ts";
import type { ChatViewState } from "./presentation/viewState.ts";
import { useResizeReadingAnchor } from "./presentation/useResizeReadingAnchor";
import { observeMarkdownScrollOrigin } from "./presentation/markdownScrollOrigin";

type RenderMessage = NonNullable<ComponentProps<typeof ThreadPrimitive.Messages>["children"]>;
type RenderSlot = { current: RenderMessage | null };
const RenderContext = createContext<RenderSlot | null>(null);
const RenderVersionContext = createContext(0);
const AvailableMessageContext = createContext<ReadonlySet<string>>(new Set());
const LiveTimeContext = createContext<LiveTimeRow | undefined>(undefined);
const RowAfterContext = createContext<((id: string) => ReactNode) | undefined>(undefined);
function RowAfter({ id }: { id: string }) {
  return useContext(RowAfterContext)?.(id);
}

function MessageTiming({ id }: { id: string }) {
  const timing = useContext(LiveTimeContext);
  return timing?.beforeId === id ? <Fragment key={timing.key}>{timing.content}</Fragment> : null;
}
function UnownedTiming() {
  const timing = useContext(LiveTimeContext);
  return timing && timing.beforeId === null
    ? <div key={timing.key} className="assistant-message-window__item assistant-message-window__item--live" style={{ position: "relative" }}>{timing.content}</div> : null;
}
const MeasureContext = createContext<((element: HTMLDivElement, id: string) => () => void) | null>(null);
const Message = memo(function Message() {
  useContext(RenderVersionContext);
  const render = useContext(RenderContext);
  const message = useAuiState(state => state.message);
  const measure = useContext(MeasureContext);
  const marker = useRef<HTMLSpanElement>(null);
  presentationWorkMetrics.messageRenders += 1;
  if (presentationWorkMetrics.messageRenderIds.length < 256) presentationWorkMetrics.messageRenderIds.push(message.id);
  useEffect(() => {
    presentationWorkMetrics.mountedMessages += 1;
    return () => { presentationWorkMetrics.mountedMessages -= 1; };
  }, []);
  const materialized = message.metadata.custom.sdableWindowPlaceholder !== true;
  useLayoutEffect(() => {
    const element = marker.current?.parentElement;
    if (materialized && element instanceof HTMLDivElement) return measure?.(element, message.id);
    return undefined;
  }, [message.id, materialized, measure]);
  return <><span hidden ref={marker} />{render?.current?.({ message })}</>;
});
const components = { Message };

type ReadingPoint = { kind: "data-reading-definition-slot" | "data-reading-part" | "data-reading-message"; id: string; top: number };
type ReadingProps = { scope: string; viewState?: ChatViewState | undefined; viewport: RefObject<HTMLDivElement | null>; children: ReactNode };

export class ReadingAnchor extends Component<ReadingProps, object, ReadingPoint[] | null> {
  override getSnapshotBeforeUpdate(previous: ReadingProps): ReadingPoint[] | null {
    const viewport = this.props.viewport.current;
    if (!viewport || this.props.viewState?.following || previous.scope !== this.props.scope
      || viewport.scrollHeight - viewport.clientHeight - viewport.scrollTop < 2) return null;
    const bounds = viewport.getBoundingClientRect();
    for (const kind of ["data-reading-definition-slot", "data-reading-part", "data-reading-message"] as const) {
      const elements = Array.from(viewport.querySelectorAll<HTMLElement>(`[${kind}]`));
      const points = elements.flatMap(element => {
        const rect = element.getBoundingClientRect();
        const id = element.getAttribute(kind)!;
        return rect.height > 0 && rect.bottom > bounds.top && rect.top < bounds.bottom
          && elements.filter(other => other.getAttribute(kind) === id).length === 1
          ? [{ kind, id, top: rect.top - bounds.top }] : [];
      });
      if (points.length) return points;
    }
    return null;
  }

  override componentDidUpdate(_previous: ReadingProps, _state: object, snapshot: ReadingPoint[] | null) {
    const viewport = this.props.viewport.current;
    if (!snapshot || !viewport) return;
    for (const point of snapshot) {
      const matches = Array.from(viewport.querySelectorAll<HTMLElement>(`[${point.kind}]`))
        .filter(element => element.getAttribute(point.kind) === point.id);
      if (matches.length !== 1 || matches[0]!.getBoundingClientRect().height === 0) continue;
      const offset = matches[0]!.getBoundingClientRect().top - viewport.getBoundingClientRect().top;
      viewport.scrollTop += offset - point.top;
      break;
    }
  }

  override render() { return this.props.children; }
}

const ESTIMATED_MESSAGE_HEIGHT = 180;
const OVERSCAN_MESSAGES = 12;

function MessageById({ id }: { id: string }) {
  const available = useContext(AvailableMessageContext);
  if (!available.has(id)) return <div data-reading-message={id} data-window-placeholder="true"
    className="assistant-message" aria-hidden="true" style={{ minHeight: ESTIMATED_MESSAGE_HEIGHT }} />;
  return <ThreadPrimitive.Unstable_MessageById messageId={id} components={components} />;
}

export type LiveTimeRow = { key: string; beforeId: string | null; content: ReactNode };
type MessageRow = { key: string; content: ReactNode; messageId?: string };

const WindowedMessageList = memo(function WindowedMessageList({ rows, viewport, scrollToEndRef, viewState, onWindowChange, readiness, onWindowReady, lastMessageId }: {
  lastMessageId: string | undefined;
  rows: readonly MessageRow[]; viewport: RefObject<HTMLDivElement | null>;
  scrollToEndRef: RefObject<(() => void) | null>;
  viewState?: ChatViewState | undefined;
  onWindowChange?: ((ids: readonly string[]) => void) | undefined;
  readiness: RefObject<(() => boolean) | null>;
  onWindowReady: () => void;
}) {
  const rowsRef = useRef(rows);
  rowsRef.current = rows;
  const lastMessage = useRef<string | undefined>(undefined);
  lastMessage.current = lastMessageId;
  const [viewportElement, setViewportElement] = useState<HTMLDivElement | null>(null);
  const windowElement = useRef<HTMLDivElement | null>(null);
  const [scrollMargin, setScrollMargin] = useState(0);
  const getItemKey = useCallback((index: number) => rows[index]?.key ?? String(index), [rows]);
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => viewportElement,
    estimateSize: () => ESTIMATED_MESSAGE_HEIGHT,
    overscan: OVERSCAN_MESSAGES,
    getItemKey,
    anchorTo: "start",
    followOnAppend: false,
    scrollEndThreshold: 24,
    scrollMargin,
    useFlushSync: false,
    directDomUpdates: true,
    directDomUpdatesMode: "transform",
    useAnimationFrameWithResizeObserver: true,
  });
  useEffect(() => {
    if (!viewportElement) return;
    const navigate = (event: Event) => {
      const id = (event as CustomEvent<string>).detail;
      const at = rowsRef.current.findIndex(row => row.messageId === id);
      if (at < 0) return;
      if (viewState) { viewState.following = false; viewState.anchor = { messageId: id, offset: 0 }; }
      virtualizer.cancelScroll();
      onWindowChange?.([id]);
      virtualizer.scrollToIndex(at, { align: "start", behavior: "instant" });
    };
    viewportElement.addEventListener("sdable-navigate-message", navigate);
    return () => viewportElement.removeEventListener("sdable-navigate-message", navigate);
  }, [viewportElement, virtualizer, viewState, onWindowChange]);
  virtualizer.shouldAdjustScrollPositionOnItemSizeChange = (item, _delta, instance) => !viewState?.following && rowsRef.current[item.index]?.messageId !== viewState?.anchor?.messageId
    && item.end <= (instance.scrollOffset ?? 0);
  useLayoutEffect(() => {
    if (viewportElement) return;
    const attach = () => {
      const element = viewport.current, window = windowElement.current;
      if (!element || !window) return;
      setScrollMargin(element.scrollTop + window.getBoundingClientRect().top - element.getBoundingClientRect().top);
      setViewportElement(element);
    };
    if (viewport.current) { attach(); return; }
    const frame = requestAnimationFrame(attach);
    return () => cancelAnimationFrame(frame);
  }, [viewportElement, viewport]);
  useLayoutEffect(() => {
    if (!viewportElement || !windowElement.current) return;
    return observeMarkdownScrollOrigin(windowElement.current, viewportElement, origin => setScrollMargin(origin.top));
  }, [viewportElement]);
  const attachWindow = useCallback((element: HTMLDivElement | null) => {
    windowElement.current = element;
    virtualizer.containerRef(element);
  }, [virtualizer]);
  useEffect(() => {
    scrollToEndRef.current = () => virtualizer.scrollToEnd({ behavior: "instant" });
    return () => { scrollToEndRef.current = null; };
  }, [virtualizer, scrollToEndRef]);
  const mounted = useRef(false);
  const initialRangePending = useRef(true);
  const openingFollow = useRef(true);
  const [rangeRevision, setRangeRevision] = useState(0);
  const measured = useRef(new Set<string>());
  const range = useRef<readonly string[]>([]);
  const publishedRange = useRef("");
  const reportReady = useRef<() => void>(() => {});
  const hasRows = lastMessage.current !== undefined;
  useLayoutEffect(() => {
    if (!hasRows) { mounted.current = false; return; }
    if (mounted.current || !viewportElement) return;
    mounted.current = true;
    const element = viewportElement;
    let cancelled = false;
    let frame = 0;
    let stableFrames = 0;
    let previousGeometry = "";
    const saved = viewState?.anchor;
    const anchorIndex = saved && !viewState?.following
      ? rowsRef.current.findIndex(row => row.messageId === saved.messageId) : -1;
    const restoringAnchor = !!saved && anchorIndex >= 0;
    if (!restoringAnchor && saved && viewState) { viewState.anchor = null; viewState.following = true; }
    openingFollow.current = !restoringAnchor;
    element.setAttribute("data-restoring-reading", "true");
    const cancel = () => {
      cancelled = true;
      cancelAnimationFrame(frame);
      element.removeAttribute("data-restoring-reading");
    };
    const cancelByHuman = () => {
      virtualizer.cancelScroll();
      if (cancelled) return;
      initialRangePending.current = false;
      openingFollow.current = false;
      cancel();
      setRangeRevision(revision => revision + 1);
    };
    element.addEventListener("wheel", cancelByHuman, { passive: true });
    element.addEventListener("touchstart", cancelByHuman, { passive: true });
    element.addEventListener("keydown", cancelByHuman);
    element.addEventListener("pointerdown", cancelByHuman);
    if (restoringAnchor) virtualizer.scrollToIndex(anchorIndex, { align: "start", behavior: "instant" });
    else virtualizer.scrollToEnd({ behavior: "instant" });
    const settle = () => {
      if (cancelled) return;
      const targetId = restoringAnchor ? saved!.messageId : lastMessage.current;
      const target = Array.from(element.querySelectorAll<HTMLElement>("[data-reading-message]"))
        .find(node => node.dataset.readingMessage === targetId);
      const ready = !!targetId && !!target && measured.current.has(targetId) && !initialRangePending.current;
      let offset = 0;
      if (ready && restoringAnchor) {
        virtualizer.cancelScroll();
        offset = target.getBoundingClientRect().top - element.getBoundingClientRect().top - saved!.offset;
        if (Math.abs(offset) > 0.5) {
          element.scrollTop += offset;
          element.dispatchEvent(new Event("scroll"));
        }
      } else if (ready) {
        offset = element.scrollHeight - element.clientHeight - element.scrollTop;
        if (Math.abs(offset) > 0.5) virtualizer.scrollToEnd({ behavior: "instant" });
      }
      const geometry = `${element.scrollTop}:${element.scrollHeight}:${element.clientHeight}`;
      stableFrames = ready && Math.abs(offset) <= 0.5 && geometry === previousGeometry ? stableFrames + 1 : 0;
      previousGeometry = geometry;
      if (stableFrames >= 2) {
        virtualizer.cancelScroll();
        openingFollow.current = false;
        cancel();
        setRangeRevision(revision => revision + 1);
        reportReady.current();
      } else frame = requestAnimationFrame(settle);
    };
    frame = requestAnimationFrame(settle);
    return () => {
      cancel();
      element.removeEventListener("wheel", cancelByHuman);
      element.removeEventListener("touchstart", cancelByHuman);
      element.removeEventListener("keydown", cancelByHuman);
      element.removeEventListener("pointerdown", cancelByHuman);
    };
  }, [virtualizer, viewportElement, viewState, onWindowChange, hasRows]);
  useLayoutEffect(() => {
    if (viewportElement && viewState?.following && !openingFollow.current) {
      virtualizer.scrollToEnd({ behavior: "instant" });
    }
  }, [rows.length, virtualizer, viewportElement, viewState]);
  const items = virtualizer.getVirtualItems();
  const observeReadingResize = useResizeReadingAnchor(viewport, viewState);
  const measure = useCallback((element: HTMLDivElement, id: string) => {
    if (presentationWorkMetrics.measuredMessages.length < 2048) presentationWorkMetrics.measuredMessages.push(id);
    virtualizer.measureElement(element);
    measured.current.add(id);
    const stop = observeReadingResize(element);
    reportReady.current();
    return () => { measured.current.delete(id); stop(); };
  }, [virtualizer, observeReadingResize]);
  const windowIds = items.flatMap(item => rows[item.index]?.messageId ? [rows[item.index]!.messageId!] : []);
  const windowKey = JSON.stringify(windowIds);
  range.current = windowIds;
  readiness.current = () => {
    const element = viewport.current;
    if (!element || initialRangePending.current || openingFollow.current || element.hasAttribute("data-restoring-reading")) return false;
    if (Math.abs((virtualizer.scrollOffset ?? 0) - element.scrollTop) > 2) return false;
    const currentIds = virtualizer.getVirtualItems().flatMap(item => rowsRef.current[item.index]?.messageId ? [rowsRef.current[item.index]!.messageId!] : []);
    const key = JSON.stringify(currentIds);
    return currentIds.length > 0 && key === JSON.stringify(range.current) && key === publishedRange.current
      && currentIds.every(id => measured.current.has(id));
  };
  reportReady.current = () => { if (readiness.current?.()) onWindowReady(); };
  useLayoutEffect(() => {
    if (!viewportElement) return;
    const lastMessageId = lastMessage.current;
    if (openingFollow.current && lastMessageId && !windowIds.includes(lastMessageId)) return;
    if (initialRangePending.current) {
      const expected = !viewState?.following && viewState?.anchor ? viewState.anchor.messageId
        : lastMessageId;
      if (!expected || !windowIds.includes(expected)) return;
      initialRangePending.current = false;
    }
    const restoring = viewportElement.hasAttribute("data-restoring-reading");
    if (restoring && viewState?.anchor && !windowIds.includes(viewState.anchor.messageId)) return;
    const visibleRange = virtualizer.range;
    const requestedIds = openingFollow.current && visibleRange
      ? items.flatMap(item => item.index >= visibleRange.startIndex && item.index <= visibleRange.endIndex
        && rowsRef.current[item.index]?.messageId ? [rowsRef.current[item.index]!.messageId!] : [])
      : windowIds;
    for (const id of requestedIds) if (presentationWorkMetrics.selectedMessages.length < 2048) presentationWorkMetrics.selectedMessages.push(id);
    onWindowChange?.(requestedIds);
    publishedRange.current = JSON.stringify(requestedIds);
    reportReady.current();
  }, [windowKey, onWindowChange, viewportElement, viewState, rangeRevision]);
  return <MeasureContext.Provider value={measure}><div ref={attachWindow} className="assistant-message-window" data-message-window="true">
    {items.map(item => {
      const row = rows[item.index];
      return <div key={item.key} data-index={item.index} className="assistant-message-window__item">
        {row?.content}
      </div>;
    })}
  </div><UnownedTiming /></MeasureContext.Provider>;
});

export function AssistantMessages({ children, scope, viewport, followOutput, version = 0, liveTimeRow, renderAfter, viewState, onWindowChange, readiness, onWindowReady, displayIds }: {
  displayIds: readonly string[];
  children: RenderMessage; scope: string; viewport: RefObject<HTMLDivElement | null>;
  followOutput: RefObject<(() => void) | null>;
  version?: number;
  liveTimeRow?: LiveTimeRow | undefined;
  renderAfter?: ((id: string) => ReactNode) | undefined;
  viewState?: ChatViewState | undefined;
  onWindowChange?: ((ids: readonly string[]) => void) | undefined;
  readiness: RefObject<(() => boolean) | null>;
  onWindowReady: () => void;
}) {
  const scrollToEndRef = useRef<(() => void) | null>(null);
  const renderSlot = useRef<RenderSlot>({ current: children });
  renderSlot.current.current = children;
  useImperativeHandle(followOutput, () => () => {
    if (viewState) { viewState.following = true; viewState.anchor = null; }
    scrollToEndRef.current?.();
  }, [viewState]);
  const sdkIds = unstable_useThreadMessageIds();
  const available = useMemo(() => new Set(sdkIds), [sdkIds]);
  const rowOwner = useRef(new MessageRows<MessageRow>());
  const baseRows = rowOwner.current.update(displayIds, scope, id => {
    presentationWorkMetrics.rowBuildVisits += 1;
    return { key: `${scope}|${id}`, messageId: id, content: <><MessageTiming id={id} /><MessageById id={id} />{id.startsWith("user:") && <RowAfter id={id} />}</> };
  });
  return <AvailableMessageContext.Provider value={available}><LiveTimeContext.Provider value={liveTimeRow}><RowAfterContext.Provider value={renderAfter}>
    <RenderContext.Provider value={renderSlot.current}>
    <RenderVersionContext.Provider value={version}>
      <WindowedMessageList lastMessageId={displayIds.at(-1)} rows={baseRows} viewport={viewport} scrollToEndRef={scrollToEndRef} viewState={viewState} onWindowChange={onWindowChange} readiness={readiness} onWindowReady={onWindowReady} />
    </RenderVersionContext.Provider>
  </RenderContext.Provider></RowAfterContext.Provider></LiveTimeContext.Provider></AvailableMessageContext.Provider>;
}
