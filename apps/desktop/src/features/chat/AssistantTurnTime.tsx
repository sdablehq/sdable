import { useEffect, useState } from "react";
import { DisclosureChevron } from "../../components/ui/Disclosure";
import { formatTurnDuration } from "./messageTurnPresentation";
import { RUN_INDICATOR_DELAY_MS } from "./turnTimePresentation";
import type { ProcessControl } from "./AssistantProcessParts";
import "./assistantCommentary.scss";

export function useRunIndicator(active: boolean, identity: string): boolean {
  const [visibleIdentity, setVisibleIdentity] = useState<string | null>(null);
  useEffect(() => {
    if (!active) {
      setVisibleIdentity(null);
      return;
    }
    const timer = setTimeout(() => setVisibleIdentity(identity), RUN_INDICATOR_DELAY_MS);
    return () => clearTimeout(timer);
  }, [active, identity]);
  return active && visibleIdentity === identity;
}

function useLiveSeconds(startedAtMs: number | null): number | null {
  const [nowMs, setNowMs] = useState(() => Date.now());
  useEffect(() => {
    if (startedAtMs === null) return;
    setNowMs(Date.now());
    const timer = setInterval(() => setNowMs(Date.now()), 250);
    return () => clearInterval(timer);
  }, [startedAtMs]);
  if (startedAtMs === null) return null;
  return Math.max(0, Math.floor((nowMs - startedAtMs) / 1_000));
}

function RunIndicator({ label }: { label: string }) {
  return <span className="assistant-turn-time__status" role="status" aria-live="polite">
    <span className="assistant-generation__dots" aria-hidden="true"><i /><i /><i /></span>
    <span className="assistant-turn-time__status-label">{label}</span>
  </span>;
}

export type TurnTimeBlockProps = {
  startedAtMs: number | null;
  live: boolean;
  settledSeconds: number | null;
  unknown: boolean;
  statusLabel: string | null;
  runningLabel: (duration: string) => string;
  settledLabel: (duration: string | null) => string;
  processLabel?: string | undefined;
  processControl?: ProcessControl | undefined;
  showTime?: boolean;
  toolVisible?: boolean;
};

export function TurnTimeBlock({ startedAtMs, live, settledSeconds, unknown, statusLabel,
  runningLabel, settledLabel, processLabel, processControl, showTime = true, toolVisible = false }: TurnTimeBlockProps) {
  const liveSeconds = useLiveSeconds(live && showTime ? startedAtMs : null);
  const seconds = showTime ? (live ? liveSeconds : settledSeconds) : null;
  const text = seconds !== null
    ? (live ? runningLabel(formatTurnDuration(seconds)) : settledLabel(formatTurnDuration(seconds)))
    : showTime && (processLabel !== undefined || unknown) ? settledLabel(null) : null;
  if (text === null && statusLabel === null && processLabel === undefined) return null;

  const value = seconds !== null && text !== null
    ? <time className="assistant-turn-time__value" dateTime={`PT${seconds}S`}>{text}</time>
    : text !== null ? <span className="assistant-turn-time__value">{text}</span> : null;
  const status = statusLabel === null ? null : <RunIndicator label={statusLabel} />;

  if (processLabel !== undefined) {
    return <button type="button" className={`disclosure-summary assistant-process-control${showTime ? " assistant-turn-time assistant-turn-time--process" : ""}`} data-disclosure-reveal="hover" data-turn-tool-summary={toolVisible || undefined}
      aria-expanded={processControl?.expanded} aria-controls={processControl?.controls} onClick={processControl?.toggle}>
      <span className={showTime ? "sr-only" : undefined}>{processLabel}</span>{value}
      <span className="assistant-turn-time__trailing">
        {status}
        <DisclosureChevron />
      </span>
    </button>;
  }

  return <div className="assistant-turn-time assistant-turn-time--static">
    {value}
    {status !== null && <span className="assistant-turn-time__trailing">{status}</span>}
  </div>;
}
