import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { locales, type Locale } from "../../i18n/locales";
import type { ActionExecution } from "../../types/action";
import { ExecutionContent } from "../actions/ExecutionContent";
import { canResumeDefinitionSave, type definitionSaveObservation } from "./definitionSavePresentation";
import { DefinitionRecoveryContent } from "./DefinitionRecoveryContent";
import type { DefinitionRecoveryFeedback } from "./useDefinitionRecovery";
import type { DefinitionSaveRequest } from "../projects/definitionSaveSubmission";

type Observation = ReturnType<typeof definitionSaveObservation>;

export function DefinitionCreationProgress({ sessionId, locale, observation, submission, liveExecution, busy, operationError, feedback, onResume, onClose }: {
  sessionId: string;
  locale: Locale;
  observation: Observation | null;
  submission?: DefinitionSaveRequest | undefined;
  liveExecution?: ActionExecution | undefined;
  busy: boolean;
  operationError?: unknown;
  feedback: DefinitionRecoveryFeedback | null;
  onResume: (sessionId: string, commandId: string) => Promise<void>;
  onClose: () => void;
}) {
  const zh = locale === "zh-CN";
  const execution: ActionExecution | undefined = observation?.execution ?? liveExecution;
  const result = observation?.result;
  const command = result?.command;
  const created = observation?.created ?? null;
  const saved = observation?.saved ?? false;
  const interrupted = !!result && result.ownerActive === false;
  const failed = execution?.status === "failed" || execution?.status === "cancelled" || !!result?.error;
  const error = result?.error ?? command?.lastError ?? operationError;
  const active = !saved && !failed && !interrupted && error == null
    && (busy || submission?.uncertain === true || !result || execution?.status === "active" || result?.ownerActive !== false);
  const resumable = !!command && canResumeDefinitionSave(result, execution);
  const status = saved ? (zh ? "已完成" : "Completed")
    : active ? (zh ? "进行中…" : "In progress…")
    : created ? (zh ? "部分成功" : "Partial success")
    : error != null || failed ? (zh ? "未完成" : "Unfinished")
    : observation?.status ?? (zh ? "等待读取结果" : "Awaiting result");
  return <ProgressDialog title={zh ? "确认并创建" : "Confirm and create"} closeLabel={locales[locale].close}
    busy={active} status={status} onClose={onClose}
    {...(execution ? { startedAtMs: execution.startedAtMs } : {})}
    {...(execution && !active ? { finishedAtMs: execution.updatedAtMs } : {})}>
    {execution ? <ExecutionContent execution={execution} locale={locale} orientation="horizontal" groupParallel={false} showOutputs={!saved}
      historicalObservation={execution.status === "active" && result?.ownerActive === false} />
      : <p className="definition-plan-creation__status" role="status">{active
        ? (zh ? "已发出创建请求，正在读取保存状态…" : "The creation request was sent; reading the save status…")
        : (zh ? "尚未观察到保存状态。" : "No save status has been observed yet.")}</p>}
    {created && !saved && <section className="definition-plan-creation__result">
      <strong>{created.title}</strong>
      <p role="status">{zh ? "Draft 已创建；完整方案尚未保存。" : "Draft created; full Definition is not saved."}</p>
    </section>}
    {error != null && <ErrorProjection error={error} locale={locale} />}
    {resumable && command && <DefinitionRecoveryContent sessionId={sessionId} command={command} locale={locale}
      feedback={feedback} onResume={onResume} />}
    {!busy && operationError != null && !resumable && submission?.uncertain && <ActionButton purpose="assist"
      onClick={() => void onResume(sessionId, submission.commandId).catch(() => undefined)}>
      {zh ? "重新查看创建结果" : "Check creation result"}
    </ActionButton>}
  </ProgressDialog>;
}
