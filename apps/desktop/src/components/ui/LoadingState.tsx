export function LoadingState({ label, inline = false }: { label: string; inline?: boolean }) {
  return <span className={inline ? "muted" : "board-loading"} role="status" aria-live="polite" aria-busy="true">{label}</span>;
}
