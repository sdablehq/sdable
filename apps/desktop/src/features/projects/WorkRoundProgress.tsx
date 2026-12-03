import { useLayoutEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import type { WorkflowControl, WorkRoundProjection } from "../../lib/desktop";
import type { useWorkRoundHistory } from "./useWorkRoundHistory";
import { WorkRoundNode, type WorkRoundReadingTarget } from "./WorkRoundNode";
import { newWorkRoundReading, revealInWorkRoundTrack, useWorkRoundReadingBoundary, type WorkRoundReading } from "./useWorkRoundReading";
import { WORK_ROUND_PHASES, workRoundIntervalPhaseReached, workRoundIntervalPresentation, workRoundIntervals, workRoundPauseLabel } from "./workRoundPresentation";
import "./workRoundPresentation.scss";

export function WorkRoundHistoryDiagnostic({ t, history: { value, error, retry } }: { t: Translation; history: ReturnType<typeof useWorkRoundHistory> }) {
  if (error == null) return null;
  return <div className="work-round-history-diagnostic" role="status">
    <span>{value?.history.length ? t.workRoundHistoryStale : t.workRoundHistoryReadFailed}</span>
    <ErrorProjection compact error={error} fallback={t.workRoundStatusFailed} />
    <ActionButton purpose="assist" onClick={() => void retry()}>{t.retry}</ActionButton>
  </div>;
}

export function WorkRoundProgress({ t, history, control, reading, onOpenSession }: {
  t: Translation; history: ReturnType<typeof useWorkRoundHistory>; control: WorkflowControl | null;
  reading?: WorkRoundReading | undefined; onOpenSession: (sessionId: string) => void;
}) {
  return <WorkRoundProgressTrack t={t} projection={history.value} control={control} reading={reading} onOpenSession={onOpenSession} />;
}

export function WorkRoundProgressTrack({ t, projection, control, reading, onOpenSession }: {
  t: Translation; projection: WorkRoundProjection | null;
  control: Pick<WorkflowControl, "playing" | "reason"> | null; reading?: WorkRoundReading | undefined;
  onOpenSession: (sessionId: string) => void;
}) {
  const localReading = useRef(newWorkRoundReading());
  const position = reading ?? localReading.current;
  const track = useRef<HTMLElement>(null);
  const [target, setTarget] = useState<WorkRoundReadingTarget>(null);
  const boundary = useWorkRoundReadingBoundary(target != null);
  const currentRoundId = projection?.round?.roundId ?? null;
  const history = projection?.history;
  const intervals = projection ? workRoundIntervals(projection.history, currentRoundId) : [];
  const currentIntervalId = intervals.find(interval => interval.isCurrent)?.id ?? null;
  useLayoutEffect(() => {
    const element = track.current;
    if (!element) return;
    element.scrollTop = position.scrollTop;
    if (!position.positioned || position.currentIntervalId !== currentIntervalId) {
      const current = element.querySelector<HTMLElement>('[aria-current="step"]');
      if (current) { revealInWorkRoundTrack(element, current); position.positioned = true; }
      position.currentIntervalId = currentIntervalId;
      position.scrollTop = element.scrollTop;
    }
  }, [currentIntervalId, position, Boolean(history?.length)]);
  useLayoutEffect(() => {
    if (target && !history?.some(round => round.roundId === target.id) && !(target.id === "control" && control?.playing === false)) setTarget(null);
  }, [history, target, control]);
  if (!projection || intervals.length === 0) return null;
  const focus = (node: HTMLElement) => { if (track.current) revealInWorkRoundTrack(track.current, node); };
  return <nav ref={track} className="work-round-progress" aria-label={t.workRoundProgress} onScroll={event => { position.scrollTop = event.currentTarget.scrollTop; }}>
    <ol className="work-round-progress__rounds">
      {intervals.map((interval, index) => {
        const facts = workRoundIntervalPresentation(t, interval, index, projection.round);
        const currentPhase = facts.isCurrent && interval.outcome == null ? facts.phase : null;
        const multipleWorkers = facts.workers.length > 1;
        const reviewerSessionId = facts.reviewerSessionId;
        return <li key={interval.id} className="work-round-progress__round">
          <WorkRoundNode id={interval.id} name={facts.accessibleLabel} current={facts.isCurrent} target={target} setTarget={setTarget} boundary={boundary} t={t} onFocus={focus}
            footer={<div className="work-round-details__roles">
              {facts.workers.map((sessionId, workerIndex) => <ActionButton key={`${sessionId}:${workerIndex}`} purpose="assist" onClick={() => onOpenSession(sessionId)}>
                {multipleWorkers ? `worker ${workerIndex + 1}` : "worker"}
              </ActionButton>)}
              {reviewerSessionId != null && <ActionButton purpose="assist" onClick={() => onOpenSession(reviewerSessionId)}>reviewer</ActionButton>}
            </div>}
            details={<><p>{facts.label}</p><dl>
              <dt>{t.workRoundRole}</dt><dd>{facts.role}</dd>
              <dt>{t.workRoundPhaseLabel}</dt><dd>{facts.phaseLabel}</dd>
              {facts.expected && <><dt>{t.workRoundExpected}</dt><dd>{facts.expected}</dd></>}
              {facts.outcome && <><dt>{t.workRoundResult}</dt><dd>{facts.outcome}</dd></>}
              {facts.submission && <><dt>{t.workRoundStageSubmission}</dt><dd>{facts.submission}</dd></>}
              {facts.review && <><dt>{t.workRoundStageReview}</dt><dd>{facts.review}</dd></>}
              {facts.handoff && <><dt>{t.workRoundHandoffLabel}</dt><dd>{facts.handoff}</dd></>}
              {facts.stopReason && <><dt>{t.workRoundStopReason}</dt><dd>{facts.stopReason}</dd></>}
            </dl></>}>
            <span className="work-round-node__label">
              {facts.label}
              {facts.symbol && <span className="work-round-node__symbol" aria-hidden="true">{facts.symbol}</span>}
            </span>
            <span className="work-round-node__ticks" aria-hidden="true" data-playing={control?.playing}>
              {WORK_ROUND_PHASES.map(phase => <i key={phase}
                data-reached={workRoundIntervalPhaseReached(interval, phase)}
                data-current={phase === currentPhase} />)}
            </span>
          </WorkRoundNode>
        </li>;
      })}
    </ol>
    {control?.playing === false && <div className="work-round-progress__paused">
      <WorkRoundNode id="control" name={workRoundPauseLabel(t, control.reason)} target={target} setTarget={setTarget} boundary={boundary} t={t} onFocus={focus}
        details={<p>{workRoundPauseLabel(t, control.reason)}</p>}><span aria-hidden="true">{control.reason === "humanStopped" ? "■" : "Ⅱ"}</span><span>{workRoundPauseLabel(t, control.reason)}</span></WorkRoundNode>
    </div>}
  </nav>;
}
