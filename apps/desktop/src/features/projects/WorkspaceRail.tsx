import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { ChevronDownIcon } from "../../components/ui/icons";
import "./workspaceRail.scss";

export function WorkspaceRail({ side, label, closeLabel, children }: { side: "left" | "right"; label: string; closeLabel: string; children: ReactNode }) {
  const query = `(max-width: ${side === "right" ? 960 : 760}px)`;
  const [compact, setCompact] = useState(() => window.matchMedia(query).matches);
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const id = useId();
  function close() { setOpen(false); trigger.current?.focus(); }
  useEffect(() => {
    const media = window.matchMedia(query);
    const update = () => { setCompact(media.matches); setOpen(false); };
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [query]);
  useEffect(() => {
    if (!compact || !open) return;
    panel.current?.querySelector<HTMLElement>("button, a, input, summary")?.focus();
    const escape = (event: KeyboardEvent) => { if (event.key === "Escape") { event.preventDefault(); setOpen(false); trigger.current?.focus(); } };
    document.addEventListener("keydown", escape);
    return () => document.removeEventListener("keydown", escape);
  }, [compact, open]);
  return <div className={`workspace-rail workspace-rail--${side}`} data-compact={compact} data-open={open}>
    <button ref={trigger} type="button" className="workspace-rail__trigger" aria-expanded={open} aria-controls={id} onClick={() => open ? close() : setOpen(true)}>{label}<ChevronDownIcon size={12} aria-hidden="true" /></button>
    {compact && open && <button type="button" className="workspace-rail__backdrop" aria-label={closeLabel} onClick={close} />}
    <div ref={panel} id={id} className="workspace-rail__panel" aria-hidden={compact && !open} inert={compact && !open}>{children}</div>
  </div>;
}
