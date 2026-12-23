import { useRef, type PointerEvent, type RefObject } from "react";
import "./deskHandle.scss";

type Props = {
  buttonRef: RefObject<HTMLButtonElement | null>;
  controls: string;
  label: string;
  expanded: boolean;
  onToggle: () => void;
};

// The rail has two widths. A short pull commits on release, without resizing
// the board or a live preview for every intermediate pointer position.
export function DeskHandle({ buttonRef, controls, label, expanded, onToggle }: Props) {
  const start = useRef<{ id: number; x: number; y: number } | null>(null);
  const dragged = useRef(false);

  function reset() {
    start.current = null;
    buttonRef.current?.style.removeProperty("--desk-pull");
  }

  function move(event: PointerEvent<HTMLButtonElement>) {
    const origin = start.current;
    if (!origin || origin.id !== event.pointerId) return false;
    const dx = event.clientX - origin.x;
    const dy = event.clientY - origin.y;
    if (Math.max(Math.abs(dx), Math.abs(dy)) > 5) dragged.current = true;
    const distance = expanded ? -dx : dx;
    const pull = Math.max(0, Math.min(distance / 18, 1));
    event.currentTarget.style.setProperty("--desk-pull", String(1 + (expanded ? -.38 : .34) * pull));
    return pull === 1 && distance > Math.abs(dy);
  }

  return (
    <button
      ref={buttonRef}
      type="button"
      className="desk-toggle"
      aria-controls={controls}
      aria-expanded={expanded}
      aria-label={label}
      title={label}
      onPointerDown={(event) => {
        if (!event.isPrimary || event.button !== 0) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        start.current = { id: event.pointerId, x: event.clientX, y: event.clientY };
        dragged.current = false;
      }}
      onPointerMove={move}
      onPointerUp={(event) => {
        if (start.current?.id !== event.pointerId) return;
        const commit = move(event);
        reset();
        if (commit) onToggle();
      }}
      onLostPointerCapture={reset}
      onPointerCancel={reset}
      onClick={(event) => {
        // A captured drag may still produce a click. Keyboard clicks have no pointer detail.
        if (!dragged.current || event.detail === 0) onToggle();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape" && start.current) {
          dragged.current = true;
          reset();
        }
        if (event.key === (expanded ? "ArrowLeft" : "ArrowRight")) {
          event.preventDefault();
          onToggle();
        }
      }}
    >
      <svg viewBox="0 0 22 64" aria-hidden="true" focusable="false">
        <path className="desk-grip-edge"
          d="M-6 0 H0 Q0 5 4 8 L11 13 Q14 15 14 19 V45 Q14 49 11 51 L4 56 Q0 59 0 64 H-6Z" />
        <path className="desk-grip-groove" d="M6.5 24V40" vectorEffect="non-scaling-stroke" />
      </svg>
    </button>
  );
}
