import type { ActionExecution } from "../../types/action";
import type { DefinitionSaveCommand, DefinitionSaveResult } from "../../types/session";
import type { Locale } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { presentAction } from "../actions/actionPresentation";
import { DefinitionRecoveryContent } from "./DefinitionRecoveryContent";
import type { DefinitionRecoveryFeedback } from "./useDefinitionRecovery";
import { ExecutionContent } from "../actions/ExecutionContent";
import { canResumeDefinitionSave, definitionSaveObservation } from "./definitionSavePresentation";

export function DefinitionSaveContent({ projectId, sessionId, command, actions, results, locale, feedback, onResume, onOpenChange, creatingChange = false }: {
  projectId: string; sessionId: string; command: DefinitionSaveCommand; actions: ActionExecution[]; results: DefinitionSaveResult[];
  locale: Locale; feedback: DefinitionRecoveryFeedback | null; onResume: (sessionId: string, commandId: string) => Promise<void>;
  onOpenChange: (id: string) => void;
  creatingChange?: boolean;
}) {
  const zh = locale === "zh-CN";
  const observation = definitionSaveObservation(projectId, sessionId, command, actions, results, locale);
  const { result, execution, created, saved, status } = observation;
  const creation = creatingChange && (created || command.canResume !== false);
  return <section className="definition-save" data-command-id={command.commandId}>
    <header><h3>{creation ? zh ? "确认并创建" : "Confirm and create" : zh ? "确认并保存" : "Confirm and save"}</h3><span role="status">{status}</span></header>
    {execution && <ExecutionContent execution={execution} locale={locale} orientation="horizontal" groupParallel={false}
      historicalObservation={execution.status === "active" && result?.ownerActive === false} />}
    <ActionButton purpose="assist" onClick={() => presentAction({ projectId, changeId: command.changeId,
      commandId: command.commandId, definition: { kind: "save", sessionId, busy: false, readOnOpen: true } })}>{zh ? "查看保存进度" : "View save progress"}</ActionButton>
    {created && <section className="definition-save__result">
      <h3>{created.title}</h3>
      <p>{saved ? zh ? "Change 已创建；完整方案已保存。" : "Change created; full Definition saved."
        : zh ? "Draft 已创建；完整方案尚未保存。" : "Draft created; full Definition is not saved."}</p>
      <MarkdownView content={created.description} />
      <ActionButton purpose="advance" onClick={() => onOpenChange(created.id)}>{zh ? "打开 Change" : "Open Change"}</ActionButton>
    </section>}
    {(result?.error ?? command.lastError) && <ErrorProjection error={result?.error ?? command.lastError} locale={locale} />}
    {canResumeDefinitionSave(result, execution) && <DefinitionRecoveryContent sessionId={sessionId} command={command} locale={locale} feedback={feedback} onResume={onResume} />}
  </section>;
}
