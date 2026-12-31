import { ReviewPoints, completePoints } from "./ReviewPoints";
import { locales } from "../../i18n/locales";
import type { ReworkReviewBasis } from "../../lib/changeOperationReads";
import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import { updateSessionData, runSessionRequest, settleSessionRequest } from "../../state/project/sessionState";
import { PreviewAnnotation } from "./previewAnnotation";
import { Fragment, useContext, useEffect, useRef, useState, useId, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { ChangeSummary, Requirement } from "../../types/change";
import type { Translation } from "../../i18n/locales";
import { getChangeReview, saveChangeReview, type ReviewDraft } from "../../lib/desktop";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { DialogCloseButton } from "../../components/ui/Dialog";
import { commandOutcomeIsUnknown, toAppResponseError } from "../../lib/errors";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import "./changeReviewEditor.scss";

export function ChangeReviewEditor({ change, requirements = [], t, onRework, dialogOpen, onCloseDialog, renderRequirement, basis, inline = false, alternatives, dialogOnly = false }: {
  change: ChangeSummary; requirements?: Requirement[]; t: Translation; onRework: (change: ChangeSummary) => Promise<void>;
  dialogOpen: boolean; onCloseDialog?: (() => void) | undefined;
  renderRequirement: (requirement: Requirement, index: number, comment: ReactNode) => ReactNode;
  dialogOnly?: boolean;
  basis?: ReworkReviewBasis | undefined;
  inline?: boolean;
  alternatives?: {discuss: () => void; explore: () => void};
}) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const project = useProjectScope(change.projectId);
  const key = JSON.stringify([change.projectId, change.id, change.candidateBasis]);
  const read = useStore(project.store, data => data.sessions.reviewDrafts[key]);
  const pendingSave = useStore(project.store, data => data.sessions.reviewSaves[key]);
  const [editors, setEditors] = useState<Record<string, ReviewDraft>>({});
  const draft = editors[key] ?? read?.value ?? null;
  const saved = read?.value ? JSON.stringify(read.value.comments) : null;
  const busy = pendingSave?.busy ?? false;
  const sourceError = pendingSave?.error ?? read?.error;
  const error = sourceError ? toAppResponseError(sourceError, t.unknownError) : null;
  const [readRevision, setReadRevision] = useState(0);
  const loadedBasis = read?.value?.candidateBasis ?? null;
  const reviewing = change.stage === "Ready" && loadedBasis === change.candidateBasis;
  const setDraft = (value: ReviewDraft) => setEditors(current => ({ ...current, [key]: value }));
  const scene = useRef({ key, dialogOpen, epoch: 0, editor: draft });
  if (scene.current.key !== key || scene.current.dialogOpen !== dialogOpen) scene.current.epoch++;
  scene.current = { key, dialogOpen, epoch: scene.current.epoch, editor: draft };
  useEffect(() => () => { scene.current.epoch++; }, []);
  useEffect(() => {
    if (!change.candidateBasis) return;
    const requestId = `review-read:${key}:${readRevision}`;
    void runSessionRequest(project, requestId, async () => {
      updateSessionData(project, state => ({ ...state, reviewDrafts: { ...state.reviewDrafts,
        [key]: { value: state.reviewDrafts[key]?.value ?? null, loading: true, error: null },
      } }));
      const baseline = project.store.getState().sessions.reviewDrafts[key]?.value;
      try {
        const value = await getChangeReview(change.projectId, change.id);
        if (value !== null && value.candidateBasis !== change.candidateBasis) throw new Error(t.reviewReworkUnavailable);
        updateSessionData(project, state => {
          const current = state.reviewDrafts[key];
          if (value && current?.value && current.value.revision > value.revision) return state;
          return { ...state, reviewDrafts: { ...state.reviewDrafts, [key]: { value, loading: false, error: null } } };
        });
      } catch (error) {
        updateSessionData(project, state => {
          if (state.reviewDrafts[key]?.value !== baseline) return state;
          return { ...state, reviewDrafts: { ...state.reviewDrafts, [key]: { value: baseline ?? null, loading: false, error } } };
        });
      } finally { settleSessionRequest(project, requestId); }
    });
  }, [project, key, change.stage, readRevision, t.reviewReworkUnavailable]);
  useEffect(() => {
    if (!dialogOpen || change.stage !== "Ready") return;
    const element = dialog.current;
    const trigger = document.activeElement;
    element?.showModal();
    element?.querySelector<HTMLTextAreaElement>("textarea")?.focus();
    return () => {
      element?.close();
      if (trigger instanceof HTMLElement && trigger.isConnected && trigger.getClientRects().length) trigger.focus({ preventScroll: true });
    };
  }, [dialogOpen, change.stage]);
  useEffect(() => { if (dialogOpen && change.stage !== "Ready") onCloseDialog?.(); }, [dialogOpen, change.stage, onCloseDialog]);
  const dirty = reviewing && draft !== null && JSON.stringify(draft.comments) !== saved;
  const annotation = useContext(PreviewAnnotation);
  const pendingPoint = inline && !!annotation?.draft;
  useUnsavedDraft(change.projectId, "change-review-draft", dirty || pendingPoint);
  async function save(submit: boolean) {
    if (!reviewing || !draft || busy || pendingPoint || !completePoints(draft.comments.observations)) return;
    const payload = JSON.stringify(draft);
    const previous = project.store.getState().sessions.reviewSaves[key];
    const request = previous?.payload === payload ? previous : { payload, id: crypto.randomUUID(), busy: false, error: null };
    const source = { ...scene.current };
    const stillCurrent = () => scene.current.key === source.key && scene.current.epoch === source.epoch && scene.current.editor === source.editor;
    await runSessionRequest(project, request.id, async () => {
      const publish = (busy: boolean, error: unknown) => updateSessionData(project, state => ({ ...state,
        reviewSaves: { ...state.reviewSaves, [key]: { ...request, busy, error } },
      }));
      publish(true, null);
      try {
        const value = dirty ? await saveChangeReview(change.projectId, change.id, draft, request.id) : draft;
        updateSessionData(project, state => ({ ...state, reviewDrafts: { ...state.reviewDrafts, [key]: { value, loading: false, error: null } } }));
        settleSessionRequest(project, request.id);
        if (stillCurrent()) setEditors(current => {
          const next = { ...current }; delete next[key]; return next;
        });
        if (submit && stillCurrent()) {
          await onRework({ ...change, revision: value.revision });
          if (scene.current.key === source.key && scene.current.epoch === source.epoch) onCloseDialog?.();
        }
        publish(false, null);
      } catch (error) {
        publish(false, error);
        if (!commandOutcomeIsUnknown(error)) settleSessionRequest(project, request.id);
      }
    });
  }
  const fields = <>
      <p>{t.reviewDraftHelp}</p>
      {reviewing && draft ? <>
        <label className="change-review__comment"><span>{t.reviewOverall}</span><textarea rows={4} value={draft.comments.overall} disabled={busy} placeholder={t.reviewReasonPlaceholder} onChange={event => setDraft({ ...draft, comments: { ...draft.comments, overall: event.target.value } })} /></label>
        <ReviewPoints value={draft.comments.observations ?? []} change={change} requirements={requirements} basis={basis}
          busy={busy} zh={t.close === locales["zh-CN"].close}
          update={observations => setDraft({...draft,comments:{...draft.comments,observations}})} />
        {change.requirementKeys.some(key => draft.comments.requirements[key]?.trim()) && <section className="change-review-dialog__items" aria-label={t.reviewDraftTitle}><h3>{t.requirements}</h3><ul>{change.requirementKeys.map((key, index) => draft.comments.requirements[key]?.trim() ? <li key={key}><strong>{t.requirements} {index + 1}</strong><p>{draft.comments.requirements[key]}</p></li> : null)}</ul></section>}
        <span role="status">{dirty || pendingPoint ? t.reviewUnsaved : t.reviewSaved}</span>
      </> : !error && <span role="status">{t.loading}</span>}
      {error && <><ErrorProjection error={error} />{!draft && <ActionButton purpose="assist" onClick={() => setReadRevision(value => value + 1)}>{t.retry}</ActionButton>}</>}
      <ActionGroup as="footer" secondary={<>
        {!inline && <ActionButton purpose="assist" disabled={busy} onClick={onCloseDialog}>{t.close}</ActionButton>}
        <ActionButton purpose="assist" disabled={busy || pendingPoint || !dirty || !completePoints(draft?.comments.observations)} onClick={() => void save(false)}>{t.reviewSaveDraft}</ActionButton>
      </>} primary={<ActionButton purpose="advance" disabled={busy || pendingPoint || !reviewing || !draft || !completePoints(draft?.comments.observations)} onClick={() => void save(true)}>{t.reviewSubmitRework}</ActionButton>} />
  </>;
  if (inline) {
    const zh = t.close === locales["zh-CN"].close;
    return <section className="change-review-inline">
      {fields}
      {alternatives && <details className="definition-reference-alternatives">
        <summary>{zh ? "想改动约定，或尝试新方向？" : "Change the agreement or explore another direction?"}</summary>
        <p>{dirty
          ? zh ? "先保存当前意见，再开始讨论。" : "Save the feedback before starting a discussion."
          : zh ? "发回修改只处理原有约定中的偏差。以下操作只打开会话草稿。" : "Rework covers the agreed scope. These actions open a conversation draft."}</p>
        <ActionButton purpose="assist" disabled={busy || dirty || pendingPoint} onClick={alternatives.discuss}>{zh ? "讨论本次约定" : "Discuss this change"}</ActionButton>
        <ActionButton purpose="assist" disabled={busy || dirty || pendingPoint} onClick={alternatives.explore}>{zh ? "另开探索" : "Explore separately"}</ActionButton>
      </details>}
    </section>;
  }
  return <section className="change-review" aria-label={t.reviewDraftTitle}>
    {!dialogOnly && <ol className="execution-verification__list">{requirements.map((requirement, index) => <Fragment key={requirement.id}>{renderRequirement(requirement, index,
      change.stage !== "Ready" && draft?.comments.requirements[requirement.id] ? <p>{draft.comments.requirements[requirement.id]}</p> : null)}</Fragment>)}</ol>
    }
    {change.stage !== "Ready" && draft?.comments.overall && <section aria-label={t.reviewOverall}><strong>{t.reviewOverall}</strong><p>{draft.comments.overall}</p></section>}
    {change.stage !== "Ready" && error && <ErrorProjection error={error} />}
    {dialogOpen && change.stage === "Ready" && createPortal(<dialog ref={dialog} className="change-review-dialog" aria-labelledby={`${id}-title`} onCancel={event => { event.preventDefault(); onCloseDialog?.(); }}>
      <header><h2 id={`${id}-title`}>{t.reviewDraftTitle}</h2><DialogCloseButton label={t.close} onClick={onCloseDialog} /></header>
      {fields}
    </dialog>, document.body)}
  </section>;
}
