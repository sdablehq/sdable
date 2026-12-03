import type { Locale } from "../../i18n/locales";
import { locales } from "../../i18n/locales";
import type { ActionExecution } from "../../types/action";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ExecutionContent } from "../actions/ExecutionContent";
import { SdableCapabilityCard } from "./SdableCapabilityCard";
import { capabilityViews } from "../../i18n/capabilityViews";

type ActionExecutionCardProps = {
  execution?: ActionExecution | undefined;
  locale: Locale;
  collapseCompleted?: boolean;
  onNextAction?: ((execution: ActionExecution) => void) | undefined;
};

export function ActionExecutionCard({ execution, locale, onNextAction, collapseCompleted = false }: ActionExecutionCardProps) {
  const t = locales[locale];
  const view = capabilityViews[locale];
  if (!execution) return null;
  const needsVisibleContent = Boolean(execution.blocker || execution.steps.some((step) => step.status === "failed"));
  const collapsed = collapseCompleted && execution.status === "completed" && !needsVisibleContent;
  const content = <ExecutionContent key={execution.id} execution={execution} locale={locale} />;
  return <SdableCapabilityCard title={t.actionExecutionTitle(execution.kind)} status={view.executionStatus[execution.status]} className="action-execution-card" data-status={execution.status} aria-live="polite"
    details={collapsed ? { label: t.startupCompletedSteps, content } : undefined}
    actions={execution.nextAction && <ActionGroup secondary={<>
      <span>{t.actionExecutionNext}</span>
      {!(onNextAction && execution.nextAction.enabled) && <strong>{t.actionExecutionNextActionLabel(execution.nextAction.key, execution.nextAction.label)}</strong>}
    </>} primary={onNextAction && execution.nextAction.enabled
      ? <ActionButton purpose="advance" onClick={() => onNextAction(execution)}>{t.actionExecutionNextActionLabel(execution.nextAction.key, execution.nextAction.label)}</ActionButton>
      : null} />}>
    {!collapsed && content}
  </SdableCapabilityCard>;
}
