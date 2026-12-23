import { useId, useRef, type Dispatch, type SetStateAction, type ReactNode } from "react";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { ActionButton } from "../../components/ui/ActionButton";
import type { Translation } from "../../i18n/locales";
import type { WorkRoundReadingBoundary } from "./useWorkRoundReading";

export type WorkRoundReadingTarget = { id: string; pinned: boolean } | null;

export function WorkRoundNode({ id, name, current, target, setTarget, boundary, t, children, details, footer, onFocus }: {
  id: string; name: string; current?: boolean; target: WorkRoundReadingTarget;
  setTarget: Dispatch<SetStateAction<WorkRoundReadingTarget>>; boundary: WorkRoundReadingBoundary | null; t: Translation;
  children: ReactNode; details: ReactNode; footer?: ReactNode; onFocus?: (node: HTMLElement) => void;
}) {
  const popup = usePopupContainer();
  const triggerId = useId();
  const trigger = useRef<HTMLButtonElement>(null);
  const suppressed = useRef(false);
  const returning = useRef(false);
  const open = target?.id === id;
  const close = (restore: boolean) => { suppressed.current = true; returning.current ||= restore; setTarget(previous => previous?.id === id ? null : previous); };
  return <Popover.Root open={open} triggerId={triggerId} modal={false} onOpenChange={(next, event) => {
    if (event.reason === "trigger-press") {
      if (open && target?.pinned) close(true);
      else { suppressed.current = false; returning.current = false; setTarget({ id, pinned: true }); }
      return;
    }
    if (next) {
      if (open || suppressed.current || (target?.pinned && target.id !== id)) { event.cancel(); return; }
      returning.current = false;
      setTarget({ id, pinned: open && Boolean(target?.pinned) });
    } else {
      if (!open || (target?.pinned && (event.reason === "trigger-hover" || event.reason === "focus-out"))) { event.cancel(); return; }
      close(event.reason === "escape-key");
    }
  }}>
    <Popover.Trigger ref={trigger} id={triggerId} className="work-round-node" aria-label={name} aria-current={current ? "step" : undefined}
      openOnHover delay={180} closeDelay={180}
      onPointerEnter={() => { suppressed.current = false; }}
      onBlur={() => { suppressed.current = false; }}
      onFocus={event => { onFocus?.(event.currentTarget); if (!suppressed.current) setTarget({ id, pinned: open && Boolean(target?.pinned) }); }}>
      {children}
    </Popover.Trigger>
    <Popover.Portal {...popup}><Popover.Positioner side="right" align="start" sideOffset={8} positionMethod="fixed" sticky
      collisionBoundary={boundary ?? undefined} collisionPadding={4} className="work-round-details-positioner">
      <Popover.Popup className="work-round-details" initialFocus={false} finalFocus={() => {
        if (!returning.current || !trigger.current?.isConnected) return false;
        suppressed.current = true; return trigger.current;
      }}>
        <header><Popover.Title>{t.workRoundDetails}</Popover.Title><ActionButton purpose="assist" onClick={() => close(true)}>{t.close}</ActionButton></header>
        <div className="work-round-details__body" tabIndex={0}>{details}</div>
        {footer && <footer className="work-round-details__footer">{footer}</footer>}
      </Popover.Popup>
    </Popover.Positioner></Popover.Portal>
  </Popover.Root>;
}
