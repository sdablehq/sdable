import { CloseIcon, DeleteIcon, EditIcon } from "../../components/ui/icons";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ActionButton } from "../../components/ui/ActionButton";
import { Dialog } from "../../components/ui/Dialog";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { IconButton } from "../../components/ui/IconButton";
import { MarkdownView } from "../../components/ui/MarkdownView";
import type { Translation } from "../../i18n/locales";
import type { OpenSpecDocumentRead, OpenSpecSpecEntry, PrincipleRecord } from "../../types/semantics";
import { SpecList } from "./SpecList";

import { CatalogReadFeedback, type CatalogReadState } from "./CatalogReadFeedback";
import { LoadingState } from "../../components/ui/LoadingState";

type PrincipleScope = "global" | "project";
type PrincipleEditField = "title" | "content" | "all" | null;

const EMPTY_DOCUMENTS: Record<string, OpenSpecDocumentRead> = {};
const noDocumentRead = () => {};

type BehaviorWorkspaceProps = {
  panel: "specs" | "principles";
  specs: OpenSpecSpecEntry[] | null;
  documents?: Record<string, OpenSpecDocumentRead> | undefined;
  onReadDocument?: ((key: string) => void) | undefined;
  onRetryDocument?: ((key: string) => void) | undefined;
  principles: PrincipleRecord[] | null;
  readState?: CatalogReadState | undefined;
  principleEditorKey: string | null;
  principleEditField: PrincipleEditField;
  principleTitleDraft: string;
  principleContentDraft: string;
  principleScope: PrincipleScope;
  principleApplicationDraft: PrincipleRecord["application"];
  savingPrinciple: boolean;
  deletingPrincipleKey: string | null;
  onProposeChange: (title: string, specKeys?: string[], principleKeys?: string[]) => void;
  onOpenPrinciple: (key: string | null, title?: string, content?: string, application?: PrincipleRecord["application"]) => void;
  onClosePrinciple: () => void;
  onEditPrincipleField: (field: "title" | "content") => void;
  onCancelPrincipleEdit: () => void;
  onSavePrinciple: () => Promise<void>;
  onReclassifyPrinciple: (principle: PrincipleRecord, scope: PrincipleScope, application: PrincipleRecord["application"]) => Promise<void>;
  onRemovePrinciple: (key: string) => Promise<void>;
  onPrincipleScopeChange: (scope: PrincipleScope) => void;
  onPrincipleTitleChange: (title: string) => void;
  onPrincipleContentChange: (content: string) => void;
  onPrincipleApplicationChange: (application: PrincipleRecord["application"]) => void;
  onDeletingPrincipleChange: (key: string | null) => void;
  t: Translation;
};

export function BehaviorWorkspace(props: BehaviorWorkspaceProps) {
  const {
    panel, specs, documents = EMPTY_DOCUMENTS, onReadDocument = noDocumentRead, onRetryDocument = noDocumentRead, principles, readState, principleEditorKey, principleEditField, principleTitleDraft,
    principleContentDraft, principleScope, principleApplicationDraft, savingPrinciple,
    deletingPrincipleKey, onProposeChange, onOpenPrinciple, onClosePrinciple,
    onEditPrincipleField, onCancelPrincipleEdit, onSavePrinciple, onReclassifyPrinciple,
    onRemovePrinciple, onPrincipleScopeChange,
    onPrincipleTitleChange, onPrincipleContentChange, onPrincipleApplicationChange,
    onDeletingPrincipleChange, t,
  } = props;

  const loaded = panel === "specs" ? specs !== null : principles !== null;
  const readFeedback = readState ? <CatalogReadFeedback read={readState} loaded={loaded} t={t} /> : null;
  if (!loaded) return (readState?.error != null || readState?.pending)
    ? readFeedback : <LoadingState label={t.loading} />;
  if (panel === "specs" && specs) {
    return <>{readFeedback}<SpecList specs={specs} documents={documents} onReadDocument={onReadDocument} onRetryDocument={onRetryDocument} onProposeChange={onProposeChange} t={t} /></>;
  }
  if (!principles) return null;

  const selectedPrinciple = principleEditorKey && principleEditorKey !== "new"
    ? principles.find((principle) => principle.key === principleEditorKey) ?? null
    : null;
  const editingPrinciple = principleEditField !== null;
  const principleDialogOpen = principleEditorKey === "new" || Boolean(selectedPrinciple) || Boolean(principleEditorKey && editingPrinciple);
  const scopedPrinciples = principles.filter((principle) => principle.scope.kind === principleScope);
  const globalPrincipleCount = principles.filter((principle) => principle.scope.kind === "global").length;
  const projectPrincipleCount = principles.length - globalPrincipleCount;

  return <div className="behavior-list principle-list">
    {readFeedback}
    <nav className="principle-scope-tabs" aria-label={t.principleScope}>
      <button type="button" className={principleScope === "global" ? "active" : ""} onClick={() => { onClosePrinciple(); onPrincipleScopeChange("global"); }}><span>{t.crossProjectPrinciples}</span><small>{globalPrincipleCount}</small></button>
      <button type="button" className={principleScope === "project" ? "active" : ""} onClick={() => { onClosePrinciple(); onPrincipleScopeChange("project"); }}><span>{t.currentProjectPrinciples}</span><small>{projectPrincipleCount}</small></button>
    </nav>
    {scopedPrinciples.length === 0 ? <div className="board-behavior__empty behavior-list__empty"><h2>{t.principlesEmptyTitle}</h2></div> : <ol className="principle-list__items">{scopedPrinciples.map((principle) => <li key={principle.key} data-session-drop-behavior-kind="principle" data-session-drop-behavior-key={principle.key}>
      <article className="principle-card">
        <button type="button" className="principle-card__body" onClick={() => onOpenPrinciple(principle.key, principle.title, principle.content, principle.application)} aria-label={`${t.openPrinciples}: ${principle.title}`}><strong>{principle.title}</strong><span>{principle.content}</span></button>
        <footer className="principle-card__footer">
          <div className="principle-card__application-selector" role="group" aria-label={`${t.principleApplication}: ${principle.title}`}>
            <button type="button" aria-pressed={principle.application === "base"} onClick={() => principle.application !== "base" && void onReclassifyPrinciple(principle, principle.scope.kind === "global" ? "global" : "project", "base")} disabled={savingPrinciple}>{t.basePrinciple}</button>
            <button type="button" aria-pressed={principle.application === "optional"} onClick={() => principle.application !== "optional" && void onReclassifyPrinciple(principle, principle.scope.kind === "global" ? "global" : "project", "optional")} disabled={savingPrinciple}>{t.optionalPrinciple}</button>
          </div>
          <ActionButton type="button" purpose="manage" onClick={() => void onReclassifyPrinciple(principle, principle.scope.kind === "global" ? "project" : "global", principle.application)} disabled={savingPrinciple}>{principle.scope.kind === "global" ? t.moveToCurrentProject : t.moveToCrossProject}</ActionButton>
        </footer>
      </article>
    </li>)}</ol>}
    {principleDialogOpen && <Dialog className="principle-dialog"><article className="principle-dialog__card" role="dialog" aria-modal="true" aria-label={principleEditorKey === "new" ? t.addPrinciple : selectedPrinciple?.title ?? principleTitleDraft}>
      <header className="principle-dialog__header"><span>{principleEditorKey === "new" ? t.addPrinciple : t.principles}</span><div className="principle-dialog__actions">
        {principleEditorKey === "new" && editingPrinciple
          ? <EditDecisionGroup confirmLabel={savingPrinciple ? t.savingPrinciple : t.savePrinciple} cancelLabel={t.cancel} onConfirm={() => void onSavePrinciple()} onCancel={onCancelPrincipleEdit} confirmDisabled={!principleTitleDraft.trim() || !principleContentDraft.trim()} busy={savingPrinciple} />
          : !editingPrinciple && <>{selectedPrinciple && (deletingPrincipleKey === selectedPrinciple.key ? <ActionGroup primary={<ActionButton purpose="destructive" onClick={() => void onRemovePrinciple(selectedPrinciple.key)} disabled={savingPrinciple}>{t.confirmDeletePrinciple}</ActionButton>} secondary={<ActionButton purpose="assist" onClick={() => onDeletingPrincipleChange(null)} disabled={savingPrinciple}>{t.cancel}</ActionButton>} /> : <ActionButton purpose="remove" onClick={() => onDeletingPrincipleChange(selectedPrinciple.key)}><DeleteIcon size={13} aria-hidden="true" />{t.deletePrinciple}</ActionButton>)}<IconButton purpose="assist" label={t.close} onClick={onClosePrinciple}><CloseIcon size={15} aria-hidden="true" /></IconButton></>}
      </div></header>
      <section className="principle-dialog__section principle-dialog__section--title">
        <div className="principle-dialog__section-heading"><label htmlFor="principle-title">{t.principleTitle}</label>{principleEditorKey !== "new" && (principleEditField === "title" ? <EditDecisionGroup className="edit-decision-group--inline" confirmLabel={savingPrinciple ? t.savingPrinciple : t.savePrinciple} cancelLabel={t.cancel} onConfirm={() => void onSavePrinciple()} onCancel={onCancelPrincipleEdit} confirmDisabled={!principleTitleDraft.trim() || !principleContentDraft.trim()} busy={savingPrinciple} /> : <IconButton purpose="assist" label={`${t.editPrinciple}: ${t.principleTitle}`} onClick={() => onEditPrincipleField("title")} disabled={editingPrinciple}><EditIcon size={14} aria-hidden="true" /></IconButton>)}</div>
        {principleEditField === "title" || principleEditField === "all" ? <input id="principle-title" autoFocus value={principleTitleDraft} onChange={(event) => onPrincipleTitleChange(event.target.value)} placeholder={t.principleTitlePlaceholder} /> : <h2>{selectedPrinciple?.title}</h2>}
        <div className="principle-dialog__classification"><span>{principleScope === "global" ? t.crossProjectPrinciples : t.currentProjectPrinciples}</span>{principleEditorKey === "new" ? <label><input type="checkbox" checked={principleApplicationDraft === "base"} onChange={(event) => onPrincipleApplicationChange(event.target.checked ? "base" : "optional")} /><span><strong>{t.basePrinciple}</strong><small>{t.basePrincipleDescription}</small></span></label> : <span>{selectedPrinciple?.application === "base" ? t.basePrinciple : t.optionalPrinciple}</span>}</div>
      </section>
      <section className="principle-dialog__section principle-dialog__section--content">
        <div className="principle-dialog__section-heading"><label htmlFor="principle-content">{t.principleContent}</label>{principleEditorKey !== "new" && (principleEditField === "content" ? <EditDecisionGroup className="edit-decision-group--inline" confirmLabel={savingPrinciple ? t.savingPrinciple : t.savePrinciple} cancelLabel={t.cancel} onConfirm={() => void onSavePrinciple()} onCancel={onCancelPrincipleEdit} confirmDisabled={!principleTitleDraft.trim() || !principleContentDraft.trim()} busy={savingPrinciple} /> : <IconButton purpose="assist" label={`${t.editPrinciple}: ${t.principleContent}`} onClick={() => onEditPrincipleField("content")} disabled={editingPrinciple}><EditIcon size={14} aria-hidden="true" /></IconButton>)}</div>
        {principleEditField === "content" || principleEditField === "all" ? <textarea id="principle-content" autoFocus={principleEditField === "content"} rows={14} value={principleContentDraft} onChange={(event) => onPrincipleContentChange(event.target.value)} placeholder={t.principlePlaceholder} /> : <MarkdownView className="principle-dialog__content" content={selectedPrinciple?.content ?? ""} />}
      </section>
    </article></Dialog>}
  </div>;
}
