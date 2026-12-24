import { WorkProperties } from "../exploration/WorkObject";
import { PreparedCheckbox } from "../orchestration/OrchestrationControls";
import { useId, useState, type ReactNode } from "react";
import type { Locale, Translation } from "../../i18n/locales";
import type { ActionExecution } from "../../types/action";
import type { Change } from "../../types/change";
import type { PrincipleRecord } from "../../types/semantics";
import { GuideIcon, PrincipleIcon, ProjectBoxIcon, SettingsIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { LineNumberedTextarea } from "../../components/ui/LineNumberedTextarea";
import { presentAction, useActionReadbacks } from "../actions/actionPresentation";
import { definitionPlanReading, type DefinitionPlanReading } from "./definitionPlanReading";
import { DefinitionDocumentContent } from "../definition/DefinitionDocumentContent";
import { AgentIntentPreview } from "../../components/agent/AgentIntentPreview";
import { ChangeDefinitionSpecsContent } from "../definition/ChangeDefinitionSpecsContent";
import { planActionTitle } from "./planActionTitle";
import { ReferenceMaterials } from "./DefinitionReferences";
import { ChangeOpenSpec } from "./ChangeOpenSpec";
import { DefinitionRevisionPanel } from "./DefinitionRevisionPanel";
import { ChangePrincipleChoices } from "./ChangePrincipleChoices";
import { CatalogReadFeedback, type CatalogReadState } from "../behavior/CatalogReadFeedback";
import { ChangeServiceSelector } from "./ChangeServiceSelector";
import { DraftGitSummary } from "./ChangeDetailWorkspace";

type FieldEditor = {
  editing: boolean;
  value: string;
  onChange: (value: string) => void;
  actions: ReactNode;
};

type Props = {
  change: Change;
  locale: Locale;
  t: Translation;
  editable: boolean;
  runtimeSelectionEditable: boolean;
  originals?: ReactNode;
  previousCheck?: ReactNode;
  description: FieldEditor;
  target: FieldEditor & { defaultRef: string; options: string[] };
  principles: { items: PrincipleRecord[] | null; read?: CatalogReadState | undefined; saving: boolean; onChange: (keys: string[]) => void };
  context: { actions: ReactNode; content: ReactNode };
  refine: { disabled: boolean; onRequest: (direction: string) => void };
  operations?: readonly ActionExecution[];
  readOnly?: boolean;
  previewEnabled?: boolean;
  servicesRevision: number;
  onServicesChanged: () => void;
};

export function ChangeDefinitionSection({
  change, locale, t, editable, runtimeSelectionEditable, description, target, principles, context,
  originals, previousCheck, refine, previewEnabled = true, servicesRevision, onServicesChanged, readOnly = false, operations = [],
}: Props) {
  const hasSavedPlan = Boolean(change.definitionDocuments);
  const planCurrent = hasSavedPlan && Boolean(change.definitionFingerprint);
  const actionTitle = planActionTitle(change, t);
  const principleItems = principles.items ?? [];
  const effectiveKeys = change.frozenDefinition?.principleKeys
    ?? [...principleItems.filter((item) => item.application === "base").map((item) => item.key), ...change.principleKeys];
  const savingPrinciples = editable && principles.saving;
  const refineAction = <RefinePlanAction key={JSON.stringify([change.projectId, change.id])} title={actionTitle} refine={refine} t={t} />;
  const showPrepared = !readOnly && change.stage === "Draft";
  return <div className="change-sheet change-definition">
    <div className="draft-description-fields">
      {previousCheck}
      {change.legacyScope && originals}
      {!readOnly && change.stage === "Running"
        ? <DefinitionRevisionPanel key={`description:${change.id}`} change={change} t={t} inlineDescription mode="current" />
        : <>
          <div className={showPrepared ? "draft-plan-heading draft-plan-heading--prepared" : "draft-plan-heading"}>
            <div className="draft-section-title-group"><span>{t.changeDescription}</span>{description.actions}</div>
            {showPrepared && <PreparedCheckbox change={change} />}
          </div>
          <section className="draft-description-field draft-description-field--description">
            {description.editing
              ? <div className="draft-description-field__editor"><LineNumberedTextarea autoFocus rows={12} value={description.value} onChange={description.onChange} aria-label={t.changeDescription} /></div>
              : change.description ? <DefinitionDocumentContent kind="description" locale={locale} className="draft-description-field__description" content={change.description} /> : null}
          </section>
        </>}
      <ChangeOpenSpec key={change.id} current={planCurrent}
        documents={change.definitionDocuments ?? null} locale={locale} t={t}
        status={change.stage === "Draft" && <DraftPlanStatus change={change} operations={operations} locale={locale} t={t} />}
        action={refineAction} specs={<ChangeDefinitionSpecsContent change={change} locale={locale} t={t} />} />
    </div>
    <aside className="change-definition-context change-inspector">
      <WorkProperties kind="change" id={change.id} showReferences={Boolean(change.legacyScope)} />
      {change.definitionDocuments
        ? <ReferenceMaterials project={change.projectId} items={change.definitionDocuments.references ?? []} zh={locale === "zh-CN"} />
        : !change.legacyScope && originals}
      <h3>{locale === "zh-CN" ? "变更设置" : "Change settings"}</h3>
      <div className="draft-description-fields">
        <section className="draft-description-field">
          <h4 className="config-label"><GuideIcon size={17} aria-hidden="true" />{t.targetRef}</h4>
          <div className="compact-setting__body draft-target-ref-row">
            {target.editing ? <div className="draft-description-field__editor">
              <select autoFocus value={target.value} onChange={event => target.onChange(event.target.value)} aria-label={t.targetRef}>
                {target.options.map(ref => <option value={ref} key={ref}>{ref}</option>)}
              </select>
            </div> : <code className="draft-description-field__value config-value">{change.destinationRef ?? target.defaultRef}</code>}
            {target.actions}
            {change.stage === "Draft" && <DraftGitSummary projectId={change.projectId} key={change.id} changeId={change.id} revision={change.revision} />}
          </div>
        </section>
        <section className="draft-description-field">
          <h4 className="config-label"><PrincipleIcon size={17} aria-hidden="true" />{t.principles}</h4>
          <div className="compact-setting__body">
            <section className="detail-section detail-definition-list detail-principles" aria-busy={savingPrinciples} data-saving={savingPrinciples || undefined}>
              {principles.read && <CatalogReadFeedback read={principles.read} loaded={principles.items !== null} t={t} />}
              {(!principles.read || principles.items !== null) && <ChangePrincipleChoices
                principles={principleItems} selectedKeys={change.principleKeys} effectiveKeys={effectiveKeys}
                disabled={savingPrinciples} t={t} onChange={editable ? principles.onChange : undefined} />}
            </section>
          </div>
        </section>
        <section className="draft-description-field">
          <h4 className="config-label"><ProjectBoxIcon size={17} aria-hidden="true" />{t.contextChanges}</h4>
          <div className="compact-setting__body">{context.content}</div>
          {context.actions && <div className="config-action">{context.actions}</div>}
        </section>
        {previewEnabled && <section className="draft-description-field">
          <h4 className="config-label"><SettingsIcon size={17} aria-hidden="true" />{locale === "zh-CN" ? "运行配置" : "Runtime configuration"}</h4>
          <div className="compact-setting__body">
            <ChangeServiceSelector key={change.id} projectId={change.projectId} changeId={change.id} serviceRevision={servicesRevision} editable={runtimeSelectionEditable} t={t} onChange={onServicesChanged} />
          </div>
        </section>}
      </div>
    </aside>
  </div>;
}

function operationDefinition(change: Change, execution: ActionExecution) {
  const commandId = execution.sourceCommandId;
  if (!commandId) return null;
  return execution.steps.some(step => step.key === "createDraft")
    ? { kind: "draftCreation" as const, source: change.predecessorChangeId ? "cancelled" as const : "form" as const, busy: false, readOnOpen: true }
    : { kind: "save" as const, sessionId: execution.sessionId ?? "", busy: false, readOnOpen: true };
}

function DraftPlanStatus({ change, operations, locale, t }: {
  change: Change; operations: readonly ActionExecution[]; locale: Locale; t: Translation;
}) {
  const reading = definitionPlanReading(change, operations);
  const readbacks = useActionReadbacks(change.id)
    .filter(readback => reading.kind !== "current" && (readback.value.definition?.kind === "save" || readback.value.definition?.kind === "draftCreation"));
  if (readbacks.length > 0) {
    return <section className="draft-plan-status" aria-label={t.openSpecTitle}>
      <p role="status">{t.definitionSaveIncomplete}</p>
      {readbacks.map(readback => <ActionButton key={readback.value.commandId} purpose="assist" onClick={() => presentAction(readback.value)}>
        {t.viewOriginalOperation}
      </ActionButton>)}
    </section>;
  }
  return <DraftPlanReadingStatus change={change} reading={reading} operations={operations} locale={locale} t={t} />;
}

function DraftPlanReadingStatus({ change, reading, operations, locale, t }: {
  change: Change; reading: DefinitionPlanReading; operations: readonly ActionExecution[]; locale: Locale; t: Translation;
}) {
  if (reading.kind === "current") return null;
  if (reading.kind === "missing" || reading.kind === "outdated") {
    return <section className="draft-plan-status" aria-label={t.openSpecTitle}>
      <strong>{t.openSpecEmptyTitle}</strong>
      <p className="muted">{reading.kind === "missing" ? t.openSpecEmptyDescription : t.openSpecOutdated}</p>
      <p className="muted">{t.draftStartNeedsPlan}</p>
    </section>;
  }
  const execution = operations.find(operation => operation.id === reading.executionId);
  const definition = execution ? operationDefinition(change, execution) : null;
  const openOriginal = execution && definition
    ? <ActionButton purpose="assist" onClick={() => presentAction({
      projectId: change.projectId, changeId: change.id, commandId: execution.sourceCommandId!, definition,
    })}>{t.viewOriginalOperation}</ActionButton>
    : null;
  if (reading.kind === "rejected") {
    return <section className="draft-plan-status" aria-label={t.openSpecTitle}>
      <strong>{t.definitionPlanRejected}</strong>
      <ErrorProjection error={reading.diagnostic} locale={locale} compact />
      {openOriginal}
    </section>;
  }
  return <section className="draft-plan-status" aria-label={t.openSpecTitle}>
    <p role="status">{t.definitionSaveIncomplete}</p>
    {reading.diagnostic != null && <ErrorProjection error={reading.diagnostic} locale={locale} compact />}
    {openOriginal}
  </section>;
}

function RefinePlanAction({ title, refine, t }: { title: string; refine: Props["refine"]; t: Translation }) {
  const titleId = useId();
  const [direction, setDirection] = useState<string | null>(null);
  const close = () => setDirection(null);

  return <div className="change-plan-flow">
    <AgentIntentPreview trigger="refinePlan">
      <ActionButton className="change-plan-flow__action" purpose="assist" onClick={() => setDirection("")} disabled={refine.disabled} aria-haspopup="dialog">
        {title}
      </ActionButton>
    </AgentIntentPreview>
    {direction !== null && <Dialog labelledBy={titleId} onClose={close}>
      <section className="confirmation-card">
        <h2 id={titleId}>{title}</h2>
        <label className="refine-plan-direction">
          <span>{t.refinePlanDirection}</span>
          <textarea rows={4} value={direction} onChange={event => setDirection(event.target.value)} />
        </label>
        <ActionGroup as="footer" className="confirmation-actions"
          secondary={<ActionButton purpose="assist" onClick={close}>{t.cancel}</ActionButton>}
          primary={<ActionButton purpose="advance" disabled={refine.disabled} onClick={() => { close(); refine.onRequest(direction); }}>{t.agentSend}</ActionButton>} />
        <DialogCloseButton label={t.close} onClick={close} />
      </section>
    </Dialog>}
  </div>;
}
