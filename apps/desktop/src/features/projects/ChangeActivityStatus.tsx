import { AttentionMark } from "../../components/ui/AttentionMark";
import { PauseIcon } from "../../components/ui/icons";
import type { Locale, Translation } from "../../i18n/locales";
import type { BoardCard } from "../../types/projection";
import { visibleExecutorWait, workRoundExecutorLabel } from "./workRoundPresentation";
import "./changeActivityStatus.scss";

export function ChangeActivityStatus({ workRound, t, locale, onOpen }: {
  workRound: BoardCard["workRound"];
  t: Translation;
  locale: Locale;
  onOpen: (() => void) | undefined;
}) {
  const pending = workRound?.pendingBlockers;
  const waiting = pending || workRound?.awaitingHuman;
  const working = workRound?.working;
  const executor = workRound && visibleExecutorWait(workRound);
  const status = <span className="change-activity-stack" role="status">
    {waiting && <span className="change-activity change-activity--attention">
      <AttentionMark label={t.workRoundBlockerPending} />
      {pending ? t.workRoundBlockersPending(pending.count) : t.workRoundBlockerPending}
    </span>}
    {working && <span className="change-activity change-activity--running">
      <svg className="change-activity__mark" viewBox="0 0 256 256" aria-hidden="true">
        <path d="M32 220v-28.5L84 130l24.5 28.88V220H32Z" />
        <path d="M115.5 156.58 166 64l70 127.5V220H115.5Z" />
      </svg>
      {waiting ? t.changeTaskStillRunning : t.changeTaskRunning}
    </span>}
    {executor && <span className="change-activity">{workRoundExecutorLabel(t, executor)}</span>}
    {!waiting && !working && !executor && <span className="change-activity">
      {workRound?.playing === false ? <><PauseIcon size={14} aria-hidden="true" />{t.workRoundPaused}</> : t.workRoundStatusUnknown}
    </span>}
    {pending?.firstTitle && <span className="board-card__question">{pending.firstTitle}</span>}
    {onOpen && <span className="board-card__reply">{locale === "zh-CN" ? "去答复" : "Respond"}<span aria-hidden="true"> →</span></span>}
  </span>;
  return onOpen ? <button type="button" className="board-card__blocker-entry" title={pending?.firstTitle}
    onClick={onOpen}>{status}</button> : status;
}
