import type { Locale } from "../../i18n/locales";
import type { ProgressNode } from "./progressNodes";
import { useDisplayClock } from "./useDisplayClock";

export function knownStepDuration(start?: number, end?: number): string | null {
  return start != null && end != null && Number.isFinite(start) && Number.isFinite(end) && end >= start
    ? ((end - start) / 1000).toFixed(1) : null;
}

export function ProgressElapsedTime({ node, locale }: { node: ProgressNode; locale: Locale }) {
  const timing = node.timing;
  const active = node.status === "running" && timing?.finishedAtMs == null && timing?.recordedDurationMs == null && Number.isFinite(timing?.startedAtMs);
  const now = useDisplayClock(active);
  if (!timing || node.displayGroup) return null;
  const duration = timing.recordedDurationMs != null
    ? Number.isFinite(timing.recordedDurationMs) && timing.recordedDurationMs >= 0 ? (timing.recordedDurationMs / 1000).toFixed(1) : null
    : knownStepDuration(timing.startedAtMs, timing.finishedAtMs ?? (active ? now ?? timing.observedAtMs : undefined));
  const text = duration == null ? locale === "zh-CN" ? "用时未知" : "Time unknown" : `${duration}${locale === "zh-CN" ? "秒" : "s"}`;
  const label = `${locale === "zh-CN" ? "步骤耗时" : "Step duration"} ${duration == null ? locale === "zh-CN" ? "未知" : "unknown" : text}`;
  return duration == null
    ? <span className="status-list__elapsed" title={label} aria-label={label}>{text}</span>
    : <time className="status-list__elapsed" dateTime={`PT${duration}S`} title={label} aria-label={label}>{text}</time>;
}
