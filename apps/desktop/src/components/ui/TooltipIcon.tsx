import { usePopupContainer } from "./PopupContainer";
import { Tooltip } from "@base-ui/react/tooltip";
import { useId, type ComponentPropsWithoutRef, type ReactElement, type ReactNode } from "react";

type TooltipIconProps = {
  label: string;
  icon?: ReactNode;
  trigger?: ReactElement;
  content?: ReactNode;
  tone?: "neutral" | "warning";
  side?: ComponentPropsWithoutRef<typeof Tooltip.Positioner>["side"];
  align?: ComponentPropsWithoutRef<typeof Tooltip.Positioner>["align"];
};

export function TooltipIcon({ label, icon, trigger, content, tone = "neutral", side = "top", align = "end" }: TooltipIconProps) {
  const popup = usePopupContainer();
  const descriptionId = useId();
  return <Tooltip.Root>
    <Tooltip.Trigger
      delay={250}
      render={trigger ?? <span className={`tooltip-icon tooltip-icon--${tone}`} tabIndex={0} aria-label={label} aria-describedby={content !== undefined ? descriptionId : undefined}>
        <span className="tooltip-icon__glyph" aria-hidden="true">{icon ?? "!"}</span>
      </span>}
    />
    <Tooltip.Portal {...popup}>
      <Tooltip.Positioner
        className="tooltip-icon__positioner"
        side={side}
        align={align}
        sideOffset={7}
        positionMethod="fixed"
        collisionAvoidance={{ side: "flip", align: "shift", fallbackAxisSide: "none" }}
        collisionPadding={8}
      >
        <Tooltip.Popup id={descriptionId} role={trigger || content !== undefined ? "tooltip" : undefined} className="tooltip-icon__popup">{content ?? label}</Tooltip.Popup>
      </Tooltip.Positioner>
    </Tooltip.Portal>
  </Tooltip.Root>;
}
