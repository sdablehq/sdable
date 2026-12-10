import { Segmented } from "antd";
import { CloseIcon, DeleteIcon, EditIcon } from "../../components/ui/icons";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ActionButton } from "../../components/ui/ActionButton";
import { Dialog } from "../../components/ui/Dialog";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { IconButton } from "../../components/ui/IconButton";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { technicalErrorDetail } from "../../lib/errors";
import type { Translation } from "../../i18n/locales";
import type { OpenSpecDocumentRead, OpenSpecSpecEntry, PrincipleRecord } from "../../types/semantics";
import { SpecList } from "./SpecList";
import {
  defaultPrincipleSort,
  sortPrinciples,
  type PrincipleApplication,
  type PrincipleScope,
  type PrincipleSort,
} from "./principleSort";

import { CatalogReadFeedback, type CatalogReadState } from "./CatalogReadFeedback";
import { LoadingState } from "../../components/ui/LoadingState";

type PrincipleEditField = "title" | "content" | "all" | null;

const EMPTY_DOCUMENTS: Record<string, OpenSpecDocumentRead> = {};
const EMPTY_ERRORS: Record<string, unknown> = {};
const noDocumentRead = () => {};
const noPrinciplePending = () => false;
const globeAsset = new URL(
  "../../../resources/third-party/fluent-emoji/globe_showing_asia-australia_flat.svg",
  import.meta.url,
).href;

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
  principleScopeDraft: PrincipleScope;
  principleApplicationDraft: PrincipleApplication;
  principleSort?: PrincipleSort | undefined;
  principleErrors?: Record<string, unknown> | undefined;
  isPrinciplePending?: ((key: string) => boolean) | undefined;
  savingPrinciple: boolean;
  deletingPrincipleKey: string | null;
  onProposeChange: (title: string, specKeys?: string[], principleKeys?: string[]) => void;
  onOpenPrinciple: (key: string | null) => void;
  onClosePrinciple: () => void;
  onEditPrincipleField: (field: "title" | "content") => void;
  onCancelPrincipleEdit: () => void;
  onSavePrinciple: () => Promise<void>;
  onReclassifyPrinciple: (principle: PrincipleRecord, scope: PrincipleScope, application: PrincipleApplication) => Promise<void>;
  onRemovePrinciple: (key: string) => Promise<void>;
  onPrincipleScopeChange: (scope: PrincipleScope) => void;
  onPrincipleTitleChange: (title: string) => void;
  onPrincipleContentChange: (content: string) => void;
  onPrincipleApplicationChange: (application: PrincipleApplication) => void;
  onDeletingPrincipleChange: (key: string | null) => void;
  t: Translation;
};

export function BehaviorWorkspace(props: BehaviorWorkspaceProps) {
  const {
    panel, specs, documents = EMPTY_DOCUMENTS, onReadDocument = noDocumentRead, onRetryDocument = noDocumentRead, principles, readState, principleEditorKey, principleEditField, principleTitleDraft,
    principleContentDraft, principleScopeDraft, principleApplicationDraft, principleSort = defaultPrincipleSort,
    principleErrors = EMPTY_ERRORS, isPrinciplePending = noPrinciplePending, savingPrinciple,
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
  const creatingPrinciple = principleEditorKey === "new";
  const principleDialogOpen = creatingPrinciple || Boolean(selectedPrinciple) || Boolean(principleEditorKey && editingPrinciple);
  const globalPrincipleCount = principles.filter((principle) => principle.scope.kind === "global").length;
  const projectPrincipleCount = principles.length - globalPrincipleCount;
  const sortedPrinciples = sortPrinciples(principles, principleSort);
  const scopeLabel = (scope: PrincipleScope) => scope === "global" ? t.crossProjectPrinciples : t.currentProjectPrinciples;
  const applicationLabel = (application: PrincipleApplication) => application === "base" ? t.basePrinciple : t.optionalPrinciple;
  const editorError = principleEditorKey ? principleErrors[principleEditorKey] : undefined;
  const scopeOptions = [
    { value: "global", label: t.crossProjectPrinciples },
    { value: "project", label: t.currentProjectPrinciples },
  ];
  const applicationOptions = [
    { value: "base", label: t.basePrinciple },
    { value: "optional", label: t.optionalPrinciple },
  ];

  return <div className="behavior-list principle-list">
    {readFeedback}
    <p className="principle-list__summary" aria-label={t.principles}>
      <span>{t.crossProjectPrinciples} {globalPrincipleCount}</span>
      <span>{t.currentProjectPrinciples} {projectPrincipleCount}</span>
      <span>{t.allPrinciples} {principles.length}</span>
    </p>
    {sortedPrinciples.length === 0 ? <div className="board-behavior__empty behavior-list__empty"><h2>{t.principlesEmptyTitle}</h2></div> : <ol className="principle-list__items">{sortedPrinciples.map((principle) => {
      const scope = principle.scope.kind;
      const targetScope: PrincipleScope = scope === "global" ? "project" : "global";
      const pending = isPrinciplePending(principle.key);
      const error = principleErrors[principle.key];
      const scopeName = `${t.principleScope}: ${scopeLabel(scope)} → ${scopeLabel(targetScope)}`;
      return <li key={principle.key} data-session-drop-behavior-kind="principle" data-session-drop-behavior-key={principle.key}>
        <article className="principle-card">
          <button type="button" className="principle-card__scope" data-scope={scope} aria-pressed={scope === "global"}
            aria-label={scopeName} title={scopeName} disabled={pending}
            onClick={() => void onReclassifyPrinciple(principle, targetScope, principle.application)}>
            <img src={globeAsset} alt="" aria-hidden="true" />
          </button>
          <button type="button" className="principle-card__body" onClick={() => onOpenPrinciple(principle.key)} aria-label={`${t.openPrinciples}: ${principle.title}`}><strong>{principle.title}</strong><span>{principle.content}</span></button>
          <footer className="principle-card__footer">
            <div className="principle-card__application" role="group" aria-label={`${t.principleApplication}: ${principle.title}`}>
              <Segmented size="small" disabled={pending} value={principle.application} options={applicationOptions}
                onChange={value => { if (value !== principle.application) void onReclassifyPrinciple(principle, scope, value as PrincipleApplication); }} />
            </div>
            {error != null && <small className="principle-card__error" role="alert">{technicalErrorDetail(error, t.unknownError)}</small>}
          </footer>
        </article>
      </li>;
    })}</ol>}
    {principleDialogOpen && <Dialog className="principle-dialog"><article className="principle-dialog__card" role="dialog" aria-modal="true" aria-label={creatingPrinciple ? t.addPrinciple : selectedPrinciple?.title ?? principleTitleDraft}>
      <header className="principle-dialog__header"><span>{creatingPrinciple ? t.addPrinciple : t.principles}</span><div className="principle-dialog__actions">
        {creatingPrinciple && editingPrinciple
          ? <EditDecisionGroup confirmLabel={savingPrinciple ? t.savingPrinciple : t.savePrinciple} cancelLabel={t.cancel} onConfirm={() => void onSavePrinciple()} onCancel={onCancelPrincipleEdit} confirmDisabled={!principleTitleDraft.trim() || !principleContentDraft.trim()} busy={savingPrinciple} />
          : !editingPrinciple && <>{selectedPrinciple && (deletingPrincipleKey === selectedPrinciple.key ? <ActionGroup primary={<ActionButton purpose="destructive" onClick={() => void onRemovePrinciple(selectedPrinciple.key)} disabled={savingPrinciple}>{t.confirmDeletePrinciple}</ActionButton>} secondary={<ActionButton purpose="assist" onClick={() => onDeletingPrincipleChange(null)} disabled={savingPrinciple}>{t.cancel}</ActionButton>} /> : <ActionButton purpose="remove" onClick={() => onDeletingPrincipleChange(selectedPrinciple.key)}><DeleteIcon size={13} aria-hidden="true" />{t.deletePrinciple}</ActionButton>)}<IconButton purpose="assist" label={t.close} onClick={onClosePrinciple}><CloseIcon size={15} aria-hidden="true" /></IconButton></>}
      </div></header>
      <section className="principle-dialog__section principle-dialog__section--title">
        <div className="principle-dialog__title-row">
          {principleEditField === "title" || principleEditField === "all" ? <input id="principle-title" autoFocus aria-label={t.principleTitle} value={principleTitleDraft} onChange={(event) => onPrincipleTitleChange(event.target.value)} /> : <h2>{selectedPrinciple?.title}</h2>}
          {!creatingPrinciple && (principleEditField === "title" ? <EditDecisionGroup className="edit-decision-group--inline" confirmLabel={savingPrinciple ? t.savingPrinciple : t.savePrinciple} cancelLabel={t.cancel} onConfirm={() => void onSavePrinciple()} onCancel={onCancelPrincipleEdit} confirmDisabled={!principleTitleDraft.trim() || !principleContentDraft.trim()} busy={savingPrinciple} /> : <IconButton purpose="assist" label={`${t.editPrinciple}: ${t.principleTitle}`} onClick={() => onEditPrincipleField("title")} disabled={editingPrinciple}><EditIcon size={14} aria-hidden="true" /></IconButton>)}
        </div>
        {creatingPrinciple
          ? <div className="principle-dialog__choices">
            <div className="principle-dialog__choice" role="group" aria-label={t.principleScope}>
              <Segmented size="small" value={principleScopeDraft} options={scopeOptions} onChange={value => onPrincipleScopeChange(value as PrincipleScope)} />
            </div>
            <div className="principle-dialog__choice" role="group" aria-label={t.principleApplication}>
              <Segmented size="small" value={principleApplicationDraft} options={applicationOptions} onChange={value => onPrincipleApplicationChange(value as PrincipleApplication)} />
            </div>
          </div>
          : <div className="principle-dialog__classification"><span>{scopeLabel(selectedPrinciple?.scope.kind ?? "project")}</span><span>{applicationLabel(selectedPrinciple?.application ?? "optional")}</span></div>}
        {editorError != null && <small className="principle-dialog__error" role="alert">{technicalErrorDetail(editorError, t.unknownError)}</small>}
      </section>
      <section className="principle-dialog__section principle-dialog__section--content">
        {!creatingPrinciple && (principleEditField === "content" ? <EditDecisionGroup className="edit-decision-group--inline principle-dialog__content-actions" confirmLabel={savingPrinciple ? t.savingPrinciple : t.savePrinciple} cancelLabel={t.cancel} onConfirm={() => void onSavePrinciple()} onCancel={onCancelPrincipleEdit} confirmDisabled={!principleTitleDraft.trim() || !principleContentDraft.trim()} busy={savingPrinciple} /> : <IconButton className="principle-dialog__content-actions" purpose="assist" label={`${t.editPrinciple}: ${t.principleContent}`} onClick={() => onEditPrincipleField("content")} disabled={editingPrinciple}><EditIcon size={14} aria-hidden="true" /></IconButton>)}
        {principleEditField === "content" || principleEditField === "all" ? <textarea id="principle-content" autoFocus={principleEditField === "content"} aria-label={t.principleContent} rows={14} value={principleContentDraft} onChange={(event) => onPrincipleContentChange(event.target.value)} /> : <MarkdownView className="principle-dialog__content" content={selectedPrinciple?.content ?? ""} />}
      </section>
    </article></Dialog>}
  </div>;
}
