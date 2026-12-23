import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import { updateSessionData, runSessionRequest, settleSessionRequest } from "../../state/project/sessionState";
import { useRef, useState } from "react";
import type { Change } from "../../types/change";
import { locales, type Locale, type Translation } from "../../i18n/locales";
import { reviseRunningDefinition } from "../../lib/desktop";
import { IconButton } from "../../components/ui/IconButton";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { LineNumberedTextarea } from "../../components/ui/LineNumberedTextarea";
import { EditIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { DefinitionDocumentContent } from "../definition/DefinitionDocumentContent";
import { ChangeRevisionDecision } from "./ChangeRevisionDecision";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError } from "../../lib/errors";
import { commandOutcomeIsUnknown } from "../../lib/errors";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import "./DefinitionRevisionPanel.scss";

export function DefinitionRevisionPanel({ change, t, locale, mode, inlineDescription = false, hideProposal = false, recoveryOnly = false }: { change: Change; t: Translation; locale?: Locale; mode: "current" | "edit" | "confirm"; inlineDescription?: boolean; hideProposal?: boolean; recoveryOnly?: boolean }) {
  const displayLocale = locale ?? (t === locales["zh-CN"] ? "zh-CN" : "en-US");
  const identity = JSON.stringify([change.projectId, change.id]);
  const [editing, setEditing] = useState<{ identity: string; text: string; revision: number } | null>(null);
  const editor = editing?.identity === identity ? editing : null;
  const setEditor = (value: { text: string; revision: number } | null) => setEditing(value ? { ...value, identity } : null);
  const projectScope = useProjectScope(change.projectId);
  const operation = useStore(projectScope.store, data => data.sessions.definitionRevisions[change.id]);
  const busy = operation?.busy ?? false;
  const current = useRef({ identity, revision: change.revision, editor });
  current.current = { identity, revision: change.revision, editor };
  const pending = change.definitionRevision;
  const visible = mode === "current"
    ? change.stage === "Running"
    : mode === "confirm"
      ? Boolean(pending) && (change.stage === "Draft" || change.stage === "Running" || change.stage === "Ready")
      : change.stage === "Running";
  const activeEditor = change.stage === "Running" ? editor : null;
  useUnsavedDraft(change.projectId, "definition-revision-draft", visible && Boolean(activeEditor && activeEditor.text !== change.description));
  if (!visible) return null;
  async function submit(operation: "edit" | "approve") {
    if (busy || operation === "approve" && !pending?.approved) return;
    const revision = operation === "edit" ? editor?.revision : pending?.revision;
    if (revision === undefined) return;
    const description = operation === "edit" ? editor?.text ?? null : null;
    const payload = JSON.stringify({ projectId: change.projectId, changeId: change.id, operation, revision, description });
    const previous = projectScope.store.getState().sessions.definitionRevisions[change.id];
    const request = previous?.payload === payload ? previous : { payload, id: crypto.randomUUID(), busy: false, error: null };
    const source = current.current;
    await runSessionRequest(projectScope, request.id, async () => {
      const publish = (busy: boolean, error: unknown) => updateSessionData(projectScope, state => ({ ...state,
        definitionRevisions: { ...state.definitionRevisions, [change.id]: { ...request, busy, error } },
      }));
      publish(true, null);
      try {
        await reviseRunningDefinition(change, operation, revision, description, request.id);
        if (current.current.identity === source.identity && current.current.revision === source.revision && current.current.editor === source.editor) setEditor(null);
        publish(false, null);
        settleSessionRequest(projectScope, request.id);
      } catch (error) {
        publish(false, error);
        if (!commandOutcomeIsUnknown(error)) settleSessionRequest(projectScope, request.id);
      }
    });
  }
  if (recoveryOnly) return pending?.approved ? <section aria-label={t.definitionProjection}>
    {operation?.error != null && <ErrorProjection error={toAppResponseError(operation.error, t.unknownError)} locale={displayLocale} />}
    <ActionButton type="button" purpose="advance" disabled={busy} onClick={() => void submit("approve")}>{t.definitionRetry}</ActionButton>
    {busy && <p role="status">{t.definitionPendingHint}</p>}
  </section> : null;
  const proposal = pending?.proposal;
  const controls = activeEditor ? <EditDecisionGroup className="draft-inline-actions edit-decision-group--inline"
    confirmLabel={t.definitionSave} cancelLabel={t.definitionCancelEdit} busy={busy}
    confirmDisabled={!activeEditor.text.trim()} onConfirm={() => void submit("edit")}
    onCancel={() => setEditor(null)}
  /> : change.stage === "Running" ? <IconButton label={t.definitionEdit} type="button" purpose="assist" disabled={busy || pending?.approved} onClick={() => setEditor({ text: change.description, revision: change.revision })}><EditIcon /></IconButton> : null;
  return <section className={`definition-revision${inlineDescription ? " definition-revision--inline" : ""}`} aria-label={mode === "confirm" ? t.definitionProposal : t.definitionEdit}>
    {inlineDescription ? <div className="draft-plan-heading"><div className="draft-section-title-group"><span>{t.changeDescription}</span>{controls}</div></div> : controls}
    {activeEditor ? <div className="draft-description-field draft-description-field--description"><div className="draft-description-field__editor">
      <LineNumberedTextarea autoFocus rows={12} aria-label={t.changeDescription} value={activeEditor.text} disabled={busy} onChange={(text) => setEditor({ ...activeEditor, text })} />
    </div></div> : (inlineDescription || mode === "current") && <section className="draft-description-field draft-description-field--description"><DefinitionDocumentContent className="draft-description-field__description" content={change.description} locale={displayLocale} kind="description" /></section>}
    {mode !== "current" && pending && !activeEditor && <div className="definition-revision__pending">
      <h3>{pending.approved ? t.definitionProjection : t.definitionProposal}</h3>
      {mode === "confirm" && proposal && !hideProposal && <ChangeRevisionDecision key={`${identity}:${pending.revision}`}
        projectId={change.projectId} changeId={change.id} revision={pending.revision} pending={!pending.approved} inline locale={displayLocale} planId={pending.planId} versionId={pending.versionId} />}
      {pending.approved && !hideProposal && <ActionButton type="button" purpose="advance" disabled={busy} onClick={() => void submit("approve")}>{t.definitionRetry}</ActionButton>}
    </div>}
    {busy && <p role="status">{t.definitionPendingHint}</p>}
  </section>;
}
