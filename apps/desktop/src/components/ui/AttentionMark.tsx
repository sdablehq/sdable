import "./AttentionMark.scss";

export function AttentionMark({ label }: { label: string }) {
  return <svg className="attention-mark" viewBox="0 0 16 16" role="img" aria-label={label}><circle cx="8" cy="8" r="7" fill="currentColor" /><path d="M8 4v5" stroke="var(--color-surface)" strokeWidth="1.7" strokeLinecap="round" /><circle cx="8" cy="11.5" r="1" fill="var(--color-surface)" /></svg>;
}
