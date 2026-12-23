import { useId, useState, type ReactNode } from "react";
import { ActionButton } from "./ActionButton";

export function ProgressDrawer({ label, contentId, children }: { label: string; contentId?: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const fallbackId = useId();
  const id = contentId ?? fallbackId;
  return <div className="progress-drawer">
    <div className="progress-drawer__rail">
      <ActionButton type="button" purpose="assist" aria-label={label} aria-expanded={open} aria-controls={id} onClick={() => setOpen(value => !value)}>
        <span className="progress-drawer__icon" aria-hidden="true" />{label}
      </ActionButton>
    </div>
    <div className="progress-drawer__content" id={id} hidden={!open}>{open && children}</div>
  </div>;
}
