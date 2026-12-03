import type { AgentTurn, SessionProviderTurn } from "../../types/session";

export function projectMessageTurnFooter(turn: AgentTurn | undefined, native?: SessionProviderTurn | null) {
  const canCopy = turn?.phase === "terminal";
  return { canCopy, finishedAtMs: canCopy ? nativeCompletionMs(native) : null };
}

export function nativeCompletionMs(native?: SessionProviderTurn | null): number | null {
  const completed = native?.completedAtMs;
  return native && completed != null && validTimestamp(completed)
    && (native.startedAtMs === null || Number.isFinite(native.startedAtMs) && completed >= native.startedAtMs)
    ? completed : null;
}

export function validTimestamp(value: number): boolean {
  return Number.isFinite(new Date(value).getTime());
}

export function shouldShowInterruptedTurnNotice(
  turn: AgentTurn | null,
  sessionId: string | undefined,
  options: { readOnly: boolean; isRunning: boolean; submissionPending: boolean },
): boolean {
  return !options.readOnly && !options.isRunning && !options.submissionPending
    && Boolean(sessionId && turn && turn.sessionId === sessionId
      && turn.phase === "terminal" && turn.status === "interrupted" && turn.outcome === "interrupted");
}

export function formatTurnDuration(seconds: number): string {
  const total = Math.max(0, Math.floor(seconds));
  if (total < 60) return `${total}s`;
  const minutes = Math.floor(total / 60);
  if (minutes < 60) return `${minutes}m ${total % 60}s`;
  return `${Math.floor(minutes / 60)}h ${minutes % 60}m ${total % 60}s`;
}

export function formatTurnCompletion(finishedAtMs: number, locale: string, nowMs = Date.now()): string {
  const finished = new Date(finishedAtMs);
  const now = new Date(nowMs);
  const isToday = finished.getFullYear() === now.getFullYear()
    && finished.getMonth() === now.getMonth()
    && finished.getDate() === now.getDate();
  return new Intl.DateTimeFormat(locale, {
    ...(isToday ? {} : { month: "2-digit", day: "2-digit" } as const),
    hour: "2-digit", minute: "2-digit", hourCycle: "h23",
  }).format(finishedAtMs);
}
