import { useEffect, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { ProgressSteps, type ProgressNode } from "../../components/ui/ProgressSteps";
import { locales, type Locale } from "../../i18n/locales";
import { readDefinitionRevision } from "../../lib/definitionRevision";
import { getDefinitionSaveCommand, getDraftCreationCommand } from "../../lib/desktop";
import { listen } from "../../lib/events";
import type { ActionExecution } from "../../types/action";
import type { DefinitionSaveResult, DraftCreationCommand } from "../../types/session";
import { resumeDraftCreation, retryDraftServiceSave } from "../projects/draftCreationOperation";
import { ExecutionContent } from "./ExecutionContent";
import type { ActionPresentation } from "./actionPresentation";

type RevisionStatus = "active" | "projectionPending" | "completed" | "notAdopted" | "unconfirmed";
type RevisionStage = "checking" | "saving" | "publishing";

export type DefinitionOperation = (
  | { kind: "save"; sessionId: string; saved?: DefinitionSaveResult; stateChanged?: boolean }
  | { kind: "revision"; requestId: string; revision: number; planId?: string | null | undefined; versionId?: string | null | undefined; status?: RevisionStatus; continuationError?: unknown }
  | { kind: "draftCreation"; source: "form" | "cancelled"; readOnOpen?: boolean }
) & { busy: boolean; error?: unknown; readOnOpen?: boolean };

export function DefinitionOperationProgress({ target, execution, locale, onClose, onOpenChange }: {
  target: ActionPresentation & { definition: DefinitionOperation };
  execution?: ActionExecution | undefined;
  locale: Locale;
  onClose: () => void;
  onOpenChange?: ((changeId: string) => void) | undefined;
}) {
  const { definition } = target;
  const t = locales[locale], zh = locale === "zh-CN";
  const title = definition.kind === "save" ? zh ? "保存方案" : "Save proposal"
    : definition.kind === "draftCreation" ? zh ? "创建草稿" : "Create draft"
    : zh ? "采纳方案修订" : "Adopt proposal revision";
  const [stages, setStages] = useState<RevisionStage[]>([]);
  const [save, setSave] = useState<DefinitionSaveResult | null>();
  const [creation, setCreation] = useState<DraftCreationCommand | null>();
  const [revision, setRevision] = useState<{ status: RevisionStatus; continuation?: { error?: unknown } | null }>();
  const [reading, setReading] = useState(false);
  const [readError, setReadError] = useState<unknown>();
  const requestId = definition.kind === "revision" ? definition.requestId : undefined;

  async function read() {
    setReading(true);
    setReadError(undefined);
    try {
      if (definition.kind === "save") setSave(await getDefinitionSaveCommand(target.projectId, target.commandId, locale));
      else if (definition.kind === "draftCreation") setCreation(await getDraftCreationCommand(target.projectId, target.commandId, locale));
      else if (target.changeId) setRevision(await readDefinitionRevision(target.projectId, target.changeId, definition.revision, definition.planId, definition.versionId));
    } catch (error) { setReadError(error); }
    finally { setReading(false); }
  }

  useEffect(() => {
    if (definition.readOnOpen) void read();
  }, [target.projectId, target.commandId, definition.readOnOpen, definition.busy]);
  useEffect(() => {
    if (!requestId) return;
    let disposed = false;
    let stop: (() => void) | undefined;
    void listen<{ projectId: string; requestId: string; stage: RevisionStage }>("sdable-definition-revision-progress", ({ payload }) => {
      if (!disposed && payload.projectId === target.projectId && payload.requestId === requestId) {
        setStages(current => current.includes(payload.stage) ? current : [...current, payload.stage]);
      }
    }).then(unlisten => { if (disposed) unlisten(); else stop = unlisten; }, () => undefined);
    return () => { disposed = true; stop?.(); };
  }, [requestId, target.projectId]);

  const saved = definition.kind === "save" ? definition.saved ?? save : null;
  const created = definition.kind === "draftCreation" ? creation?.createdChange ?? null : saved?.createdChange ?? null;
  const derivedExecution = definition.kind === "draftCreation" ? creation?.action ?? undefined : saved?.action;
  const liveAction = derivedExecution && (!execution || derivedExecution.revision >= execution.revision) ? derivedExecution : execution;
  const revisionStatus = definition.kind === "revision" ? definition.status ?? revision?.status : undefined;
  const draftDefinitionComplete = definition.kind === "draftCreation" ? creation?.definition != null : false;
  const draftPartial = definition.kind === "draftCreation" && created != null
    && (definition.error != null || liveAction?.status === "failed" || liveAction?.status === "needsInput");
  const success = definition.kind === "draftCreation"
    ? !definition.busy && created != null && definition.error == null && liveAction?.status === "completed" && (definition.source === "form" || draftDefinitionComplete || liveAction.steps.every(step => step.status === "completed" || step.status === "skipped"))
    : saved?.result?.status === "completed" || revisionStatus === "completed";
  const busy = !success && (definition.busy || reading || (definition.error == null && revisionStatus === "active")
    || (definition.kind === "draftCreation" ? (liveAction?.status === "active" && definition.error == null) || (created == null && liveAction == null && definition.error == null) : !!saved?.ownerActive && liveAction?.status === "active"));
  const error = definition.kind === "save" ? saved?.error ?? definition.error ?? readError
    : definition.kind === "draftCreation" ? definition.error ?? creation?.error ?? readError
    : definition.error ?? readError;
  const continuationError = definition.kind === "revision" ? definition.continuationError ?? revision?.continuation?.error : null;
  const hasFailure = error != null || liveAction?.status === "failed" || revisionStatus === "projectionPending";
  const validationRejected = liveAction?.steps.some(step => step.key === "validate" && step.status === "failed") ?? false;
  const status = success ? zh ? "已完成" : "Completed"
    : busy ? zh ? "进行中…" : "In progress…"
    : draftPartial ? zh ? "部分成功" : "Partial success"
    : revisionStatus === "projectionPending" ? zh ? "修订已保存，文件待完成" : "Revision saved, files pending"
    : hasFailure ? zh ? "未完成" : "Unfinished"
    : definition.kind === "save" && definition.stateChanged || revisionStatus === "notAdopted" || revisionStatus === "unconfirmed" ? zh ? "未采纳" : "Not adopted"
    : zh ? "等待读取结果" : "Awaiting result";
  const stageTitles = zh ? { checking: "核对提案", saving: "保存修订", publishing: "更新方案文件" }
    : { checking: "Check proposal", saving: "Save revision", publishing: "Update proposal files" };
  const nodes: ProgressNode[] = stages.map((stage, index) => {
    const phase = success || index < stages.length - 1 ? "success" : busy ? "running" : hasFailure ? "failed" : "pending";
    return { id: stage, title: stageTitles[stage], status: phase, statusLabel: index < stages.length - 1 ? (zh ? "已完成" : "Completed") : status, relations: "known", dependsOn: index ? [stages[index - 1]!] : [] };
  });
  const diagnostics = (error != null || continuationError != null) ? <>
    <ErrorProjection error={error} locale={locale} />
    {continuationError != null && <><p>{zh ? "修订已保存，接续失败。" : "Revision saved; continuation failed."}</p><ErrorProjection error={continuationError} locale={locale} /></>}
  </> : undefined;
  const draftResult = definition.kind === "draftCreation" && created != null && !success
    ? <section className="definition-plan-creation__result">
      <strong>{created.title}</strong>
      <p role="status">{validationRejected
        ? zh ? "草稿已创建，方案需要修订。" : "Draft created; the proposal needs revision."
        : definition.source === "form"
          ? zh ? "草稿已创建；服务配置尚未保存。" : "Draft created; service configuration is not saved."
          : zh ? "草稿已创建；方案尚未保存。" : "Draft created; the Definition is not saved."}</p>
    </section>
    : null;
  const withoutDefinitionBody = definition.kind === "draftCreation"
    && creation?.definition == null && liveAction?.status === "completed";
  const displayExecution = definition.kind === "draftCreation" && liveAction
    ? { ...liveAction, steps: liveAction.steps.filter(step => !(withoutDefinitionBody
      && step.status === "skipped"
      && ["prepareWorkspace", "writeDocuments", "validate", "projectRequirements", "finish"].includes(step.key))) }
    : liveAction;
  const draftActions = definition.kind === "draftCreation" && created != null
    ? <>
      {!validationRejected && (liveAction?.status === "failed" || (error != null && definition.source === "cancelled"))
        ? <ActionButton purpose="assist" onClick={() => resumeDraftCreation(target.projectId, target.commandId)}>{zh ? "重试保存" : "Retry save"}</ActionButton>
        : null}
      {error != null && definition.source === "form"
        ? <ActionButton purpose="assist" onClick={() => void retryDraftServiceSave(target.projectId, target.commandId)}>{zh ? "重试保存配置" : "Retry service configuration"}</ActionButton>
        : null}
      <ActionButton purpose="advance" onClick={() => onOpenChange?.(created.id)}>{zh ? "打开草稿" : "Open Draft"}</ActionButton>
    </>
    : null;

  const creationFailureActions = definition.kind === "draftCreation" && created == null
    && (liveAction?.status === "failed" || error != null)
    ? <ActionButton purpose="assist" onClick={() => resumeDraftCreation(target.projectId, target.commandId)}>{zh ? "重试" : "Retry"}</ActionButton>
    : null;

  return <ProgressDialog title={title} closeLabel={t.close} busy={busy} status={status} onClose={onClose}
    actions={!busy && !success && (draftActions ?? creationFailureActions ?? <ActionButton purpose="assist" onClick={() => void read()}>{zh ? "读取结果" : "Read result"}</ActionButton>)}
    details={liveAction || nodes.length ? undefined : diagnostics} detailsLabel={zh ? "进度详情" : "Progress details"}>
    {displayExecution ? <ExecutionContent execution={displayExecution} locale={locale} orientation="horizontal" details={diagnostics} />
      : nodes.length ? <ProgressSteps identity={target.commandId} label={title} locale={locale} orientation="horizontal" items={nodes} output={diagnostics} /> : null}
    {!liveAction && definition.kind === "draftCreation" && <p role="status">{busy
      ? zh ? "已发出创建请求，正在读取进度…" : "The creation request was sent; reading its progress…"
      : zh ? "尚未观察到创建进度。" : "No creation progress has been observed yet."}</p>}
    {draftResult}
  </ProgressDialog>;
}
