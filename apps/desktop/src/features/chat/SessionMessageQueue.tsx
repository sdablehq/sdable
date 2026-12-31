import { InputBlocks } from "./InputBlocks";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { Fragment, useEffect } from "react";
import { useStore } from "zustand";
import type { ProjectStore } from "../../state/project/projectStore";
import { useProjectScope } from "../../state/project/useProjectStore";
import { updateSessionData, runSessionRequest, settleSessionRequest } from "../../state/project/sessionState";
import { resendSessionMessage, reviseSessionMessage, resumeSessionMessages, type QueuedSessionMessage } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { locales, type Locale } from "../../i18n/locales";
import { EditIcon, DeleteIcon, PlayIcon, RefreshIcon, WarningIcon } from "../../components/ui/icons";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { IconButton } from "../../components/ui/IconButton";
import { ActionButton } from "../../components/ui/ActionButton";
import "./SessionMessageQueue.scss";

import { emptyQueueRead, isUnfinishedQueueMessage, refreshSessionQueue, retainSessionQueue, sessionQueueIsObserved, type QueueRow } from "../../state/project/sessionQueue";

import { isQueueInputFailure, promptDeliveryLabel, queueDiagnosticLabel, type QueueTranscript } from "./useQueueTranscript";

export function SessionMessageFailure({ error, locale, delivery }: {
  error: unknown; locale: Locale; delivery?: QueuedSessionMessage["promptDelivery"];
}) {
  const receipt = promptDeliveryLabel(delivery, locale);
  const label = locale === "zh-CN" ? "消息失败，查看详情" : "Message failed, view details";
  return <details className="session-message-queue__failure">
    <summary aria-label={label} title={label}><WarningIcon size={18} aria-hidden="true" /></summary>
    <div className="session-message-queue__failure-detail">
      {receipt && <div>{receipt}</div>}
      <ErrorProjection error={error ?? (locale === "zh-CN" ? "消息失败，未提供诊断" : "Message failed; no diagnostic supplied")} locale={locale} compact />
    </div>
  </details>;
}

export function SessionMessageQueue({ projectId, sessionId, locale, onEdit, editDisabled, projection }: {
  projectId: string; sessionId: string; locale: Locale; onEdit: (message: QueuedSessionMessage) => Promise<void>;
  editDisabled: boolean; projection: Pick<QueueTranscript, "composerRows">;
}) {
  const t = locales[locale];
  const project = useProjectScope(projectId);
  const state = useStore(project.store, data => data.sessions.queues[sessionId] ?? emptyQueueRead);
  const queue = state.value, busy = state.busy;
  const readError = state.error ? toAppResponseError(state.error, t.unknownError) : null;
  useEffect(() => retainSessionQueue(project, sessionId), [project, sessionId]);
  const mutate = (action: () => Promise<void>) => runQueueMutation(project, sessionId, action);
  const surfaceRows = projection.composerRows.map((row: QueueRow) => ({
    ...row,
    failed: isQueueInputFailure(row.state),
    label: queueDiagnosticLabel(row, queue.retryTurnId, locale),
  }));
  const pauseText = locale === "zh-CN" ? {
    interrupted: "由于你中断了当前响应，旧消息已保留；新消息仍可执行",
    failed: "由于执行失败，旧消息已保留；新消息仍可执行",
    recovered: "应用恢复后，旧消息已保留；新消息仍可执行",
    turnEnded: "当前响应已结束，旧消息已保留；新消息仍可执行",
    uncertain: "投递结果尚未确认，请先解决未决准入",
  } : {
    interrupted: "Earlier messages held because you interrupted the current response",
    failed: "Earlier messages held because execution failed",
    recovered: "Earlier messages held after recovery",
    turnEnded: "Earlier messages held because the current response ended",
    uncertain: "Earlier messages held because delivery is unconfirmed",
  };
  const pauseLabel = queue.pauseReason ? pauseText[queue.pauseReason] : (locale === "zh-CN" ? "旧消息已保留；新消息仍可执行" : "Earlier messages held; new messages can run");
  const paused = queue.messages.some(message => message.state === "suspended" || message.state === "uncertain");
  if (!paused && !surfaceRows.length && !(readError || queue.error)) return null;
  return <div className="session-message-queue" aria-label={t.pendingInputLabel}>
    {paused && <div className="session-message-queue__row session-message-queue__pause">
      <span className="session-message-queue__pause-content" title={pauseLabel}>{pauseLabel}</span>
      <ActionButton purpose="advance" disabled={busy || queue.messages.some(message => message.state === "steering" || message.state === "uncertain")} onClick={() => void mutate(() => resumeSessionMessages(sessionId))}><PlayIcon size={14} />{locale === "zh-CN" ? "恢复旧消息" : "Resume earlier messages"}</ActionButton>
    </div>}
    {surfaceRows.map(row => <Fragment key={row.turnId}>
      <div className="session-message-queue__row" data-turn-id={row.turnId}>
        {row.label && <span className="session-message-queue__status" role="status">{row.label}</span>}
        {row.input?.structured && <InputBlocks blocks={row.input.structured.blocks} locale={locale} />}
        {(row.input?.structured?.text ?? row.input?.content) && <details className="session-message-queue__reader">
          <DisclosureSummary>
            <span className="session-message-queue__content session-message-queue__body">{row.input?.structured?.text ?? row.input?.content}</span>
          </DisclosureSummary>
        </details>}
        {row.input && row.input.images.length > 0 && <span className="session-message-queue__images">{t.pendingInputImages(row.input.images.length)}</span>}
        <div className="session-message-queue__actions">
          {row.failed && <SessionMessageFailure error={row.error} locale={locale} />}
          {row.message && renderSessionMessageActions({ project, sessionId, message: row.message, locale, editDisabled, onEdit, busy })}
        </div>
      </div>
      {!row.failed && row.error != null && <ErrorProjection error={typeof row.error === "string" ? row.error : toAppResponseError(row.error, t.unknownError)} compact />}
    </Fragment>)}
    {(readError || queue.error) && <ErrorProjection error={readError || queue.error} compact />}
  </div>;
}

async function runQueueMutation(project: ProjectStore, sessionId: string, action: () => Promise<void>) {
  const key = `queue:${sessionId}`;
  return runSessionRequest(project, key, async () => {
    updateSessionData(project, data => ({ ...data, queues: { ...data.queues, [sessionId]: { ...(data.queues[sessionId] ?? emptyQueueRead), busy: true } } }));
    try {
      await action();
    } catch {  }
    finally {
      await refreshSessionQueue(project, sessionId);
      updateSessionData(project, data => {
        const queues = { ...data.queues };
        if (sessionQueueIsObserved(project, sessionId)) queues[sessionId] = { ...(queues[sessionId] ?? emptyQueueRead), busy: false };
        else delete queues[sessionId];
        return { ...data, queues };
      });
      settleSessionRequest(project, key);
    }
  });
}

function renderSessionMessageActions({ project, sessionId, message, locale, editDisabled, onEdit, busy }: {
  project: ProjectStore; sessionId: string; message: QueuedSessionMessage; locale: Locale;
  editDisabled: boolean; onEdit: (message: QueuedSessionMessage) => Promise<void>; busy: boolean;
}) {
  if (!isUnfinishedQueueMessage(message)) return null;
  const t = locales[locale];
  return <>
    <IconButton purpose="assist" label={t.editPendingInput}
      disabled={busy || editDisabled || !["pending", "suspended"].includes(message.state) || message.transcriptSequence != null}
      onClick={() => void runQueueMutation(project, sessionId, () => onEdit(message))}><EditIcon size={14} /></IconButton>
    <IconButton purpose="destructive" label={t.deletePendingInput}
      disabled={busy || !["pending", "suspended", "uncertain"].includes(message.state)}
      onClick={() => void runQueueMutation(project, sessionId, () => reviseSessionMessage(sessionId, message.turnId, message.revision, null))}><DeleteIcon size={14} /></IconButton>
  </>;
}

export function SteeringResendAction({ projectId, sessionId, message, locale }: {
  projectId: string; sessionId: string; message: QueuedSessionMessage; locale: Locale;
}) {
  const project = useProjectScope(projectId);
  const busy = useStore(project.store, data => data.sessions.queues[sessionId]?.busy ?? false);
  return <IconButton purpose="advance" className="assistant-message__user-resend"
    label={locales[locale].resendSteeringMessage}
    disabled={busy || message.state !== "uncertain"}
    onClick={() => void runQueueMutation(project, sessionId, () => resendSessionMessage(sessionId, message.turnId, message.revision))}>
    <RefreshIcon size={20} aria-hidden="true" />
  </IconButton>;
}

export function SteeringInputActions({ projectId, ...props }: {
  projectId: string; sessionId: string; message: QueuedSessionMessage; locale: Locale;
  editDisabled: boolean; onEdit: (message: QueuedSessionMessage) => Promise<void>;
}) {
  const project = useProjectScope(projectId);
  const busy = useStore(project.store, data => data.sessions.queues[props.sessionId]?.busy ?? false);
  return <div className="session-message-queue__actions">{renderSessionMessageActions({ project, ...props, busy })}</div>;
}
