import { useState } from "react";
import { ProjectResources } from "../settings/ProjectResources";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { LoadingState } from "../../components/ui/LoadingState";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { locales, type Locale } from "../../i18n/locales";
import type { Change, ChangeGitGraph } from "../../types/change";
import type { DraftStartBasis } from "../../lib/changeOperationReads";
import type { ChangeExecutionRecovery } from "../../lib/executionRecovery";
import { executionRecoveryCopy } from "../../i18n/executionRecoveryCopy";
import { shortCommit } from "../../lib/commitIdentity";
import "./approveAndRun.css";

export type ApproveAndRunBasis = { kind: "draft"; change: DraftStartBasis; graph: ChangeGitGraph; locale: Locale }
  | { kind: "healthy"; change: Change; locale: Locale }
  | { kind: "recovery"; observation: ChangeExecutionRecovery; locale: Locale };
export type ApproveAndRunRead =
  | { status: "loading" }
  | { status: "ready"; basis: ApproveAndRunBasis }
  | { status: "failed"; error: unknown }
  | { status: "unavailable"; reason: string };

type Props = {
  locale: Locale;
  read: ApproveAndRunRead;
  operation?: "resume" | "rework" | undefined;
  onReturn: () => void;
  onRetry?: (() => void) | undefined;
  onApprove: (basis: ApproveAndRunBasis) => void;
};

export function ApproveAndRunDialog({ locale, read, operation, onReturn, onRetry, onApprove }: Props) {
  const t = locales[locale];
  const c = executionRecoveryCopy[locale];
  const basis = read.status === "ready" ? read.basis : null;
  const [filesBlocked, setFilesBlocked] = useState(() => "__TAURI_INTERNALS__" in window);
  const change = basis?.kind === "recovery" ? basis.observation.change : basis?.change;
  const commit = basis?.kind === "draft" ? basis.graph.currentCommit : basis?.kind === "recovery" ? basis.observation.recovery?.commit : undefined;
  const graph = basis?.kind === "draft" ? basis.graph : null;
  const current = graph?.commits.find(commit => commit.commit === graph.currentCommit);
  const observed = graph?.commits.find(commit => commit.commit === graph.observationCommit);
  const drifted = graph && graph.currentCommit !== graph.observationCommit;

  return <Dialog className="approve-and-run-dialog">
    <section className="confirmation-card approve-and-run-dialog__card" role="dialog" aria-modal="true" aria-labelledby="approve-and-run-title">
      <DialogCloseButton label={t.close} onClick={onReturn} />
      <h2 id="approve-and-run-title">{operation ? c.title(operation) : t.changeExecutionTitle}</h2>
      <div className="approve-and-run-dialog__body" aria-busy={read.status === "loading"}>
        {read.status === "loading" && <LoadingState label={t.changeExecutionLoading} />}
        {read.status === "failed" && <><ErrorProjection error={read.error} locale={locale} />{onRetry && <ActionButton purpose="assist" onClick={onRetry}>{t.retry}</ActionButton>}</>}
        {read.status === "unavailable" && <><p role="status">{read.reason}</p>{onRetry && <ActionButton purpose="assist" onClick={onRetry}>{t.retry}</ActionButton>}</>}
        {basis?.kind === "recovery" && basis.observation.recovery && <>
          <h3>{basis.observation.change.title}</h3>
          <MarkdownView content={basis.observation.change.description} />
          <p className="muted">{t.changeExecutionRevision(basis.observation.change.revision)}</p>
          <p>{basis.observation.recovery.definitionConfirmed ? t.changeExecutionPlanConfirmed : t.changeExecutionPlanUnconfirmed}</p>
          <dl className="approve-and-run-dialog__basis">
            <div><dt>{c.path}</dt><dd><code>{basis.observation.recovery.worktreePath}</code></dd></div>
            <div><dt>{c.source}</dt><dd>{c.sourceName(basis.observation.recovery.source)}</dd></div>
            <div><dt>{t.changeExecutionRef}</dt><dd><code>{basis.observation.recovery.branch}</code></dd></div>
            <div><dt>{t.changeExecutionCommit}</dt><dd><code title={basis.observation.recovery.commit}>{shortCommit(basis.observation.recovery.commit)}</code></dd></div>
          </dl>
          <p className="notice notice--warning">{c.loss} {basis.observation.recovery.lossExplanation}</p>
          <p className="muted">{c.approvalBoundary}</p>
        </>}
        {basis?.kind === "draft" && graph && <>
          <h3>{basis.change.title}</h3>
          <MarkdownView content={basis.change.description} />
          <p className="muted">{t.changeExecutionRevision(basis.change.revision)}</p>
          <p>{t.changeExecutionPlanConfirmed}</p>
          <dl className="approve-and-run-dialog__basis">
            <div><dt>{t.changeExecutionRef}</dt><dd><code>{graph.refName}</code></dd></div>
            <div><dt>{t.changeExecutionCommit}</dt><dd>{current?.summary ?? t.changeExecutionMessageUnavailable}<code title={graph.currentCommit}>{shortCommit(graph.currentCommit)}</code></dd></div>
          </dl>
          {drifted ? <div className="notice notice--warning">
            <p>{graph.commitsAhead === null ? t.changeGitDifferent : t.changeGitAdvanced(graph.commitsAhead)}</p>
            <p>{t.changeDriftObserved(observed?.summary ?? t.changeExecutionMessageUnavailable, shortCommit(graph.observationCommit))}</p>
            <p>{t.changeDriftCurrent(current?.summary ?? t.changeExecutionMessageUnavailable, shortCommit(graph.currentCommit))}</p>
          </div> : <p className="muted">{t.changeExecutionSameCommit}</p>}
          {graph.dirty && <p className="notice notice--warning">{t.changeExecutionDirty}</p>}
          <p className="muted">{t.changeExecutionDescription(graph.refName)}</p>
          <p className="muted">{t.changeExecutionApprovalBoundary}</p>
        </>}
        {change && basis && <ProjectResources key={change.id + ":" + change.revision + ":" + commit} preparing
          projectId={change.projectId} locale={locale} {...(commit ? {commit} : { changeId: change.id, revision: change.revision })}
          onBlocked={setFilesBlocked} onReady={()=>onApprove(basis)} />}
      </div>
      <ActionGroup className="confirmation-actions"
        secondary={<ActionButton purpose="assist" onClick={onReturn}>{operation ? t.cancel : t.changeExecutionReturn}</ActionButton>}
        primary={<ActionButton purpose="advance" disabled={!basis || filesBlocked} onClick={() => { if (basis) onApprove(basis); }}>{basis?.kind === "recovery" ? c.confirm(basis.observation.operation) : t.changeExecutionContinue}</ActionButton>} />
    </section>
  </Dialog>;
}
