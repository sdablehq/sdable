import { DragPaneIcon } from "./icons";
import type { useFloatingPosition } from "./useFloatingPosition";
import "./floatingGrip.scss";

export function FloatingGrip({ zh, floating }: { zh: boolean; floating: ReturnType<typeof useFloatingPosition> }) {
  const label = zh ? "拖动或用方向键移动，点击复位" : "Drag or use arrow keys to move. Click to reset.";
  return (
    <button
      type="button"
      className="floating-grip"
      title={label}
      aria-label={label}
      {...floating.handle}
      onKeyDown={floating.key}
      onClick={floating.reset}
    >
      <DragPaneIcon aria-hidden="true" />
    </button>
  );
}
