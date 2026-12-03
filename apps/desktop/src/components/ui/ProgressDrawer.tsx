import { useId, useState, type ReactNode } from "react";
import { IconButton } from "./IconButton";

export function ProgressDrawer({ label, contentId, children }: { label: string; contentId?: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const fallbackId = useId();
  const id = contentId ?? fallbackId;
  return <div className="progress-drawer">
    <div className="progress-drawer__rail">
      <IconButton purpose="assist" label={label} aria-expanded={open} aria-controls={id} onClick={() => setOpen(value => !value)}>
        <span className="progress-drawer__icon" aria-hidden="true" />
      </IconButton>
    </div>
    <div className="progress-drawer__content" id={id} hidden={!open}>{open && children}</div>
  </div>;
}
