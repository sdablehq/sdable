import { ActionButton } from "../../components/ui/ActionButton";
import { useState, type KeyboardEvent } from "react";
import { ArrowUpIcon } from "../../components/ui/icons";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { cancelAgentTurn, listAgentTurns, recoverEvidenceReview, sendAgentMessage } from "../../lib/desktop";
import { commandOutcomeIsUnknown } from "../../lib/errors";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { Locale, Translation } from "../../i18n/locales";
import type { AgentSession } from "../../types/session";
import { useEvidenceReview } from "../evidence/useEvidenceReview";
import { applyMarkdownComposerEdit, markdownComposerEdit } from "../chat/markdownComposerInput";
import "../chat/assistantComposer.scss";

export function ReviewerContinuation({ session, changeId, revision, locale, t, onRefresh }: {
  session: AgentSession; changeId: string; revision: string; locale: Locale; t: Translation; onRefresh: () => void;
}) {
  const owner = useWorkspaceOwner();
  const input = useWorkspaceValue(session.projectId, state => state.reviewerInputs[session.id]);
  const read = useEvidenceReview({ projectId: session.projectId, changeId, reviewSessionId: session.id }, revision, t.unknownError);
  const [stopping, setStopping] = useState(false);
  const [stopError, setStopError] = useState<unknown>(null);
  const [recovering, setRecovering] = useState(false);
  const [recoveryError, setRecoveryError] = useState<unknown>(null);
  const continuation = read.error || read.loading ? null : read.detail?.continuation;
  const zh = locale === "zh-CN";
  const continuationSummary = continuation?.stopRequested ? (zh ? "正在停止该复核，等待实际结束。" : "Waiting for the review to stop.")
    : read.detail?.codebase != null ? (zh ? "该复核已有正式结论。" : "This review already has a formal result.")
    : continuation?.active ? (zh ? "该复核仍在运行或收束。" : "This review is still running or finishing.")
    : (zh ? "暂时无法继续复核。" : "This review cannot continue right now.");
  const text = input?.text ?? "";
  const pending = input?.pending ?? false;
  const unfinished = !read.error && !read.loading && read.detail?.codebase === null;
  const canEdit = Boolean(unfinished && (continuation?.canContinue || pending));
  const canSend = Boolean(unfinished && continuation?.canContinue && !continuation.active && !pending && !input?.uncertainTurn);
  const canStop = Boolean(unfinished && continuation?.active && !continuation.stopRequested && !stopping);
  const canRecover = Boolean(unfinished && continuation && !continuation.canContinue && (continuation.recoveryAvailable || recoveryError != null));
  const update = (change: Parameters<typeof owner.editReviewerInput>[2]) => owner.editReviewerInput(session.projectId, session.id, change);
  const refresh = () => { read.retry(); onRefresh(); };
  const submit = async () => {
    const current = owner.read(session.projectId).reviewerInputs[session.id];
    if (!canSend || !text.trim() || current?.pending || current?.uncertainTurn) return;
    const version = current?.version ?? 0;
    const turnId = `turn:${crypto.randomUUID()}`;
    update(value => ({ ...value, pending: true, error: null }));
    try {
      const operation = sendAgentMessage(session.id, turnId, session.model ?? "", session.reasoningEffort, session.serviceTier, text, locale, "requestApproval", [], [], "composer");
      read.retry();
      await operation;
      update(value => ({ ...value, text: value.version === version ? "" : value.text, pending: false, error: null }));
    } catch (error) {
      update(value => ({ ...value, pending: false, uncertainTurn: commandOutcomeIsUnknown(error) ? { id: turnId, version } : null, error }));
    } finally { refresh(); }
  };
  const reconcile = async () => {
    const request = owner.read(session.projectId).reviewerInputs[session.id]?.uncertainTurn;
    if (!request) return;
    try {
      const turns = await listAgentTurns(session.id);
      if (turns.some(turn => turn.id === request.id && turn.sessionId === session.id)) {
        update(value => value.uncertainTurn?.id !== request.id ? value : { ...value, text: value.version === request.version ? "" : value.text, uncertainTurn: null, error: null });
      }
    } catch (error) { update(value => ({ ...value, error })); }
    finally { refresh(); }
  };
  const stop = async () => {
    if (!canStop) return;
    setStopping(true); setStopError(null);
    try { await cancelAgentTurn(session.id); } catch (error) { setStopError(error); }
    finally { setStopping(false); refresh(); }
  };
  const recover = async () => {
    if (!canRecover || recovering) return;
    setRecovering(true); setRecoveryError(null);
    try { await recoverEvidenceReview(session.projectId, changeId, session.id); }
    catch (error) { setRecoveryError(error); }
    finally { setRecovering(false); refresh(); }
  };
  const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (!canEdit || event.defaultPrevented || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return;
    const target = event.currentTarget;
    const edit = markdownComposerEdit(target.value, target.selectionStart, target.selectionEnd, {
      key: event.key, shiftKey: event.shiftKey, ctrlKey: event.ctrlKey, metaKey: event.metaKey, altKey: event.altKey,
    });
    if (edit && applyMarkdownComposerEdit(target, edit)) event.preventDefault();
    else if (!edit && event.key === "Enter" && !event.shiftKey) { event.preventDefault(); void submit(); }
  };
  return <div className="reviewer-continuation">
    {read.error && <ErrorProjection error={read.error} locale={locale} compact />}
    {read.error && <ActionButton purpose="assist" type="button" onClick={read.retry}>{locale === "zh-CN" ? "重试读取" : "Retry reading"}</ActionButton>}
    {continuation?.stopRequested || continuation?.active || read.detail?.codebase != null
      ? continuation?.reason && <p role="status">{continuationSummary}</p>
      : continuation?.reason && <ErrorProjection error={continuation.diagnostic ?? continuation.reason} locale={locale} compact summary={continuationSummary} />}
    {recovering && <p role="status">{locale === "zh-CN" ? "正在核对正式结果并收束原执行…" : "Checking the formal result and settling the original execution…"}</p>}
    {recoveryError != null && <ErrorProjection error={recoveryError} locale={locale} compact />}
    {canRecover && <ActionButton purpose="advance" type="button" busy={recovering} onClick={() => void recover()}>{recoveryError != null ? (locale === "zh-CN" ? "重试恢复复核" : "Retry recovery") : (locale === "zh-CN" ? "恢复复核" : "Recover review")}</ActionButton>}
    {input?.uncertainTurn && <><p role="status">{locale === "zh-CN" ? "发送结果未知，请先核对原会话记录。" : "The send outcome is unknown; check the original session history."}</p><ActionButton purpose="assist" type="button" onClick={() => void reconcile()}>{locale === "zh-CN" ? "重新读取发送结果" : "Check send outcome"}</ActionButton></>}
    {input?.error != null && <ErrorProjection error={input.error} locale={locale} compact />}
    {stopError != null && <ErrorProjection error={stopError} locale={locale} compact />}
    {(continuation?.canContinue || text || pending) && <form className="assistant-composer" onSubmit={event => { event.preventDefault(); void submit(); }}>
      <div className="assistant-composer__input-area"><textarea value={text} readOnly={!canEdit} aria-label={locale === "zh-CN" ? "给 reviewer 的核查线索" : "Review guidance"} placeholder={locale === "zh-CN" ? "输入核查线索或继续指令" : "Enter review guidance"} onKeyDown={keyDown} onChange={event => { if (!canEdit) return; const next = event.target.value; update(value => ({ ...value, text: next, version: value.version + 1 })); }} /></div>
      <div className="assistant-composer__toolbar"><div className="assistant-composer__leading" /><div className="assistant-composer__trailing"><button type="submit" className="assistant-composer__send" disabled={!canSend || !text.trim()} aria-label={t.agentSend}><ArrowUpIcon size={20} aria-hidden="true" /></button></div></div>
    </form>}
    {unfinished && continuation?.active && <ActionButton purpose="destructive" type="button" onClick={() => void stop()} disabled={!canStop}>{t.agentStop}</ActionButton>}
  </div>;
}
