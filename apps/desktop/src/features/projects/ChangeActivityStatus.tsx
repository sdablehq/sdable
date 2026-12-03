import { AttentionMark } from "../../components/ui/AttentionMark";
import type { Translation } from "../../i18n/locales";
import type { BoardCard, ChangeRuntimeSummary } from "../../types/projection";
import { changeActivityPresentation } from "./changeActivityPresentation";
import { workRoundBlockerLabel } from "./workRoundPresentation";
import "./changeActivityStatus.scss";

export function ChangeActivityStatus({ runtime, awaitingHuman, workRound, t }: {
  runtime?: Pick<ChangeRuntimeSummary, "integrity" | "state"> | null | undefined;
  awaitingHuman?: boolean;
  workRound?: BoardCard["workRound"];
  t: Translation;
}) {
  const original = workRound !== undefined ? workRound?.working ? "running" : null : changeActivityPresentation(runtime);
  const waiting = workRound !== undefined ? workRound?.awaitingHuman : awaitingHuman;
  const pending = workRound?.pendingBlockers;
  const attentionLabel = pending ? workRoundBlockerLabel(t, pending.count) : t.changeNeedsAttention;
  const activity = waiting ? "attention" : original;
  if (!activity) return null;
  const secondary = waiting && original === "running" ? "running"
    : runtime?.state.stage === "running" ? runtime.state.notices[1] : undefined;
  return <span className="change-activity-stack" role="status"><span className={`change-activity change-activity--${activity}`}>
    {activity === "running"
      ? <svg className="change-activity__mark" viewBox="0 0 256 256" aria-hidden="true"><path d="M32 220v-28.5L84 130l24.5 28.88V220H32Z" /><path d="M115.5 156.58 166 64l70 127.5V220H115.5Z" /></svg>
      : <AttentionMark label={pending?.firstTitle ?? attentionLabel} />}
    <span>{activity === "running" ? t.changeTaskRunning : attentionLabel}</span>
    {activity === "running" && <span className="change-activity__dots" aria-hidden="true"><span>.</span><span>.</span><span>.</span></span>}
  </span>{secondary === "running" && <span className="change-activity__secondary">{t.changeTaskStillRunning}</span>}</span>;
}
