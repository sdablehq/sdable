import { useEffect, useRef, type ReactNode } from "react";
import "./agent-interaction-panel.scss";

export function AssistantInputStack({ extension, children }: { extension: ReactNode; children: ReactNode }) {
  return <div className="assistant-input-stack">
    {extension && <div className="assistant-input-stack__extension">{extension}</div>}
    <div className="assistant-input-stack__composer">{children}</div>
  </div>;
}

export function InteractionPanel({ title, busy, onCancel, children, className = "", showTitle = true, focusPanel = false, autoFocus = true }: {
  title?: string; busy: boolean; onCancel?: (() => void) | undefined; children: ReactNode; className?: string; showTitle?: boolean; focusPanel?: boolean; autoFocus?: boolean;
}) {
  const panel = useRef<HTMLElement>(null);
  useEffect(() => {
    const previous = document.activeElement;
    const editing = previous instanceof HTMLElement && (previous.matches("input, textarea, select, [contenteditable=true]") || Boolean(previous.closest(".agent-interaction-panel")));
    if (autoFocus && !editing && panel.current?.getClientRects().length) (focusPanel ? panel.current : panel.current?.querySelector<HTMLElement>("input, select, textarea, button, a[href]"))?.focus({preventScroll: true});
    if (!autoFocus) return;
    return () => {
      requestAnimationFrame(() => {
        if (document.activeElement === document.body && previous instanceof HTMLElement && previous.isConnected && previous.getClientRects().length) previous.focus();
      });
    };
  }, [focusPanel, autoFocus]);
  return <section ref={panel} className={`agent-interaction-panel ${className}`} role={title ? "region" : undefined} tabIndex={focusPanel ? -1 : undefined} aria-label={title} aria-busy={busy} onKeyDown={event => {
    if (event.key === "Escape" && onCancel) { event.preventDefault(); event.stopPropagation(); if (!busy) onCancel(); }
  }}>
    {showTitle && title && <h2>{title}</h2>}
    {children}
  </section>;
}
