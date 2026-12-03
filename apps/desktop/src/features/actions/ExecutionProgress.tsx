import type { ActionExecution } from "../../types/action";
import type { Locale } from "../../i18n/locales";
import { ExecutionContent } from "./ExecutionContent";
import { ExecutionRuntimeLogs } from "./ExecutionRuntimeLogs";

export function ExecutionProgress({ execution, locale }: { execution: ActionExecution; locale: Locale }) {
  return <ExecutionContent execution={execution} locale={locale} orientation={execution.kind === "stopAll" || execution.kind === "acceptChange" ? "vertical" : "horizontal"}
    details={execution.attemptId ? <ExecutionRuntimeLogs key={`${execution.projectId}:${execution.attemptId}:${execution.id}`} projectId={execution.projectId} attemptId={execution.attemptId} status={execution.status} locale={locale} /> : undefined} />;
}
