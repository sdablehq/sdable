import { useDefinitionDraft } from "./useDefinitionState";
import { editDefinitionDraft, clearDefinitionDraft, readDefinitionDraft } from "../../state/workspace/definitionState";
import { workspaceStore, type WorkspaceStore } from "../../state/workspace/workspaceStore";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError } from "../../lib/errors";
import { reportedOperation } from "../../lib/errorReporting";
import { InteractionPanel } from "./InteractionPanel";
import { useCallback, useRef, useState, type ReactNode } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { locales, type Locale } from "../../i18n/locales";
import type { DefinitionConfirmationResponse } from "../../types/session";

type PlanConfirmationCardProps = {
  locale: Locale;
  disabled?: boolean;
  pending?: boolean;
  revisionDisabled?: boolean | undefined;
  revisionNotice?: ReactNode;
  submissionError?: unknown;
  identity: string;
  allowApproval?: boolean;
  approveLabel?: string;
  revisionOnly?: boolean;
  onSubmit: (content: string, approved: boolean) => Promise<void | DefinitionConfirmationResponse>;
};

export const definitionAdjustmentDraft = (identity: string, owner: WorkspaceStore = workspaceStore) => readDefinitionDraft(owner, identity)?.content;

export function PlanConfirmationCard({ locale, disabled = false, onSubmit, identity, allowApproval = true, approveLabel, revisionOnly = false, pending = false, submissionError, revisionDisabled = false, revisionNotice }: PlanConfirmationCardProps) {
  const { owner, draft } = useDefinitionDraft(identity);
  const { content, customizing } = draft;
  const [error, setError] = useState<unknown>(null);
  const updateContent = (value: string) => editDefinitionDraft(owner, identity, { content: value });
  const updateCustomizing = (value: boolean) => editDefinitionDraft(owner, identity, { customizing: value });
  const focusOnOpen = useRef(false);
  const focusRevisionInput = useCallback((input: HTMLTextAreaElement | null) => {
    if (!input || !focusOnOpen.current) return;
    focusOnOpen.current = false;
    input.focus({ preventScroll: true });
  }, []);
  const openRevisionInput = () => {
    focusOnOpen.current = true;
    updateCustomizing(true);
  };
  const submittingRef = useRef(false);
  const [localSubmitting, setSubmitting] = useState(false);
  const submitting = localSubmitting || pending;
  const visibleError = error ?? submissionError;
  const t = locales[locale];

  async function submit(value: string, approved: boolean) {
    if (submitting || submittingRef.current || disabled || !value.trim() || (approved ? !allowApproval : revisionDisabled)) return;
    const submittedRevision = draft.revision;
    submittingRef.current = true;
    setSubmitting(true);
    try {
      await reportedOperation(() => onSubmit(value.trim(), approved), { locale, title: t.planConfirmationTitle });
      if (!approved) clearDefinitionDraft(owner, identity, submittedRevision);
      setError(null);
    } catch (reason) {
      setError(reason);
    } finally {
      submittingRef.current = false;
      setSubmitting(false);
    }
  }

  const approveAction = <ActionButton purpose="advance" onClick={() => void submit(t.planConfirmationApproveMessage, true)} disabled={submitting || disabled || !allowApproval}>{approveLabel ?? t.planConfirmationApprove}</ActionButton>;
  const sendChangesAction = <ActionButton purpose="manage" onClick={() => void submit(content, false)} disabled={submitting || disabled || revisionDisabled || !content.trim()}>{t.planConfirmationSendChanges}</ActionButton>;
  const customizeAction = <ActionButton purpose="manage" onClick={openRevisionInput} disabled={submitting || disabled}>{revisionOnly ? (locale === "zh-CN" ? "修订或重试" : "Revise or retry") : t.planConfirmationCustomize}</ActionButton>;

  return <InteractionPanel className="plan-confirmation-card" busy={submitting} autoFocus={false} onCancel={customizing ? () => updateCustomizing(false) : undefined}>
    {visibleError != null && <ErrorProjection error={toAppResponseError(visibleError, t.unknownError)} locale={locale} />}
    {revisionNotice}
    {submitting && <p role="status">{locale === "zh-CN" ? "正在提交…" : "Submitting response…"}</p>}
    {customizing && <textarea ref={focusRevisionInput} value={content} onChange={(event) => updateContent(event.target.value)} placeholder={t.planConfirmationPlaceholder} disabled={submitting || disabled} />}
    <ActionGroup as="footer" secondary={customizing ? approveAction : customizeAction} primary={customizing ? sendChangesAction : approveAction} />
  </InteractionPanel>;
}
