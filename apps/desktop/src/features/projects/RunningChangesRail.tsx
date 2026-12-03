import { useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent, type ReactNode } from "react";

const minimumHeight = 96;
const defaultHeightLimit = 0.5;
const manualHeightLimit = 0.75;
const keyboardStep = 24;

type RunningChangesRailProps = {
  collapsed: boolean;
  onToggle: () => void;
  title: string;
  children: ReactNode;
};

export function RunningChangesRail({ collapsed, onToggle, title, children }: RunningChangesRailProps) {
  const id = useId();
  const areaRef = useRef<HTMLElement>(null);
  const [height, setHeight] = useState<number | null>(null);
  const [position, setPosition] = useState<{ min: number; max: number; now: number }>();
  const [dragging, setDragging] = useState(false);
  const drag = useRef<{ pointerId: number; startY: number; startHeight: number; previousHeight: number | null } | null>(null);

  function measure() {
    const area = areaRef.current!;
    const railHeight = area.parentElement!.clientHeight;
    return {
      min: Math.min(minimumHeight, railHeight * defaultHeightLimit),
      max: railHeight * manualHeightLimit,
      now: area.getBoundingClientRect().height,
    };
  }

  useLayoutEffect(() => {
    const area = areaRef.current;
    if (collapsed || !area?.parentElement) return;
    const syncPosition = () => setPosition(measure());
    syncPosition();
    const observer = new ResizeObserver(syncPosition);
    observer.observe(area);
    observer.observe(area.parentElement);
    return () => observer.disconnect();
  }, [collapsed]);

  function resize(next: number, { min, max } = measure()) {
    setHeight(Math.min(max, Math.max(min, next)));
  }

  function startDrag(event: PointerEvent<HTMLDivElement>) {
    if (!event.isPrimary || event.button !== 0 || drag.current) return;
    event.preventDefault();
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = { pointerId: event.pointerId, startY: event.clientY, startHeight: measure().now, previousHeight: height };
    setDragging(true);
  }

  function moveDrag(event: PointerEvent<HTMLDivElement>) {
    const active = drag.current;
    if (active?.pointerId !== event.pointerId) return;
    resize(active.startHeight + event.clientY - active.startY);
  }

  function finishDrag(event: PointerEvent<HTMLDivElement>, canceled = false) {
    const active = drag.current;
    if (active?.pointerId !== event.pointerId) return;
    drag.current = null;
    setDragging(false);
    if (canceled) setHeight(active.previousHeight);
  }

  function resizeWithKey(event: KeyboardEvent<HTMLDivElement>) {
    const bounds = measure();
    let next: number;
    switch (event.key) {
      case "ArrowUp": next = bounds.now - keyboardStep; break;
      case "ArrowDown": next = bounds.now + keyboardStep; break;
      case "Home": next = bounds.min; break;
      case "End": next = bounds.max; break;
      default: return;
    }
    event.preventDefault();
    if (!drag.current) resize(next, bounds);
  }

  return <section
    ref={areaRef}
    className={`chat-change-group chat-change-running chat-change-group--divider${collapsed ? "" : " chat-change-running--expanded"}`}
    style={collapsed ? undefined : {
      height: height ?? undefined,
      minHeight: `min(${minimumHeight}px, ${defaultHeightLimit * 100}%)`,
      maxHeight: `${(height === null ? defaultHeightLimit : manualHeightLimit) * 100}%`,
    }}
  >
    <div className="chat-change-group__header chat-change-group__header--static">
      <button type="button" id={`${id}-title`} className="chat-change-group__project-toggle" aria-expanded={!collapsed} onClick={onToggle}>
        <span className="chat-change-group__title">{title}</span>
      </button>
    </div>
    {!collapsed && <>
      <div id={`${id}-list`} className="chat-change-running__list"><div className="chat-change-list">{children}</div></div>
      <div
        className="chat-change-running__resize"
        data-dragging={dragging || undefined}
        role="separator"
        tabIndex={0}
        aria-orientation="horizontal"
        aria-labelledby={`${id}-title`}
        aria-controls={`${id}-list`}
        aria-valuemin={position && Math.round(position.min)}
        aria-valuemax={position && Math.round(position.max)}
        aria-valuenow={position && Math.round(position.now)}
        onKeyDown={resizeWithKey}
        onPointerDown={startDrag}
        onPointerMove={moveDrag}
        onPointerUp={finishDrag}
        onPointerCancel={(event) => finishDrag(event, true)}
        onLostPointerCapture={(event) => finishDrag(event, true)}
      />
    </>}
  </section>;
}
