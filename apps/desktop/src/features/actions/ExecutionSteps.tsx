import type { ReactNode } from "react";
import type { ActionStep } from "../../types/action";
import { locales, type Locale } from "../../i18n/locales";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressSteps, type ProgressNode } from "../../components/ui/ProgressSteps";
import type { StatusListOrientation } from "../../components/ui/StatusList";
import { executionHierarchy } from "./executionHierarchy";
import { groupParallelProgress } from "../../components/ui/groupProgressNodes";
import { isGitMaterialChange, gitMaterialChangeMessage } from "../../lib/lifecycleResult";
import { isDependencyBlockedStep } from "./executionStepStatus";
import { executionRecoveryCopy } from "../../i18n/executionRecoveryCopy";

const copy = {
  "zh-CN": { waiting: "等待处理", stage: "执行阶段" },
  "en-US": { waiting: "Awaiting action", stage: "Execution stage" },
} as const;

export function executionProgressNodes({ executionId, steps, locale, needsInput = false, historicalObservation = false, observedAtMs, summarizedDiagnostic, renderOutput, titleForStep, groupParallel = true, idFor, dependencyFor }: {
  groupParallel?: boolean;
  executionId: string;
  steps: ActionStep[];
  locale: Locale;
  needsInput?: boolean;
  historicalObservation?: boolean;
  observedAtMs?: number;
  summarizedDiagnostic?: ActionStep["diagnostic"];
  renderOutput?: (step: ActionStep) => ReactNode;
  titleForStep?: (step: ActionStep) => string | undefined;
  idFor?: (step: ActionStep) => string;
  dependencyFor?: (key: string) => string;
}) {
  const t = locales[locale], c = copy[locale];
  const hierarchy = executionHierarchy(steps);
  const failedKeys = new Set(steps.filter(step => step.status === "failed" && !isDependencyBlockedStep(step)).map(step => step.key));
  const blocked = new Set<string>();
  for (let changed = true; changed;) {
    changed = false;
    for (const step of steps) {
      if (step.status !== "pending" || blocked.has(step.key)) continue;
      if ((step.dependsOn ?? []).some(key => failedKeys.has(key) || blocked.has(key))) {
        blocked.add(step.key);
        changed = true;
      }
    }
  }
  const stepLabel = (step: ActionStep) => {
    const knownLabel = t.actionExecutionStepLabel(step.key);
    const recovery = executionRecoveryCopy[locale].steps;
    return titleForStep?.(step)
      ?? (Object.hasOwn(recovery, step.key) ? recovery[step.key as keyof typeof recovery] : undefined)
      ?? (knownLabel !== step.key ? knownLabel : step.label ?? c.stage);
  };
  function project(step: ActionStep): ProgressNode {
    const detail = step.detail?.trim() ? /^\d+$/.test(step.detail) ? t.actionExecutionStepDetail(step.key, step.detail) : step.detail : null;
    const output = renderOutput?.(step);
    const title = stepLabel(step);
    const originalLabel = step.label && step.label !== title ? step.label : null;
    const children = hierarchy.children.get(step.key) ?? [];
    const historical = historicalObservation && step.status === "active";
    const dependencyBlocked = isDependencyBlockedStep(step) || blocked.has(step.key);
    const materialChanged = isGitMaterialChange(step.diagnostic);
    return {
      id: idFor?.(step) ?? step.key,
      title,
      status: materialChanged && step.status === "failed" ? "skipped" : dependencyBlocked ? "dependency-blocked" : historical ? "pending" : step.status === "active" ? "running" : step.status === "completed" ? "success" : step.status,
      statusLabel: materialChanged ? gitMaterialChangeMessage(locale) : historical ? locale === "zh-CN" ? "历史观察" : "Historical observation" : dependencyBlocked ? locale === "zh-CN" ? "前置失败，未执行" : "Not executed: prerequisite failed" : t.actionStepStatus(step.status),
      timing: { startedAtMs: step.startedAtMs, finishedAtMs: step.finishedAtMs, observedAtMs },
      ...(historical ? { attention: locale === "zh-CN" ? "历史观察" : "Historical observation" } : dependencyBlocked ? { attention: locale === "zh-CN" ? "前置失败，未执行" : "Not executed: prerequisite failed" }
        : needsInput && (step.status === "active" || step.status === "pending") ? { attention: c.waiting } : {}),
      ...(step.dependsOn != null ? { dependsOn: step.dependsOn.map(key => dependencyFor?.(key) ?? key), relations: "known" as const } : { relations: "unknown" as const }),
      detail: historical || step.timeoutSeconds != null || originalLabel || detail || output ? <>
        {historical && <p>{locale === "zh-CN" ? "记录更新时间（采样时间见详情）" : "Record updated (sample time in details)"}: {observedAtMs != null ? new Date(observedAtMs).toLocaleString(locale) : locale === "zh-CN" ? "未知" : "unknown"}</p>}
        {step.timeoutSeconds != null && <p>{t.actionStepTimeout(step.timeoutSeconds)}</p>}
        {originalLabel && <pre>{originalLabel}</pre>}
        {detail && <pre>{detail}</pre>}
        {output}
      </> : undefined,
      ...(step.diagnostic && step.diagnostic !== summarizedDiagnostic ? { diagnostic: <ErrorProjection error={step.diagnostic} locale={locale} /> } : {}),
      ...(children.length ? { children: children.map(project) } : {}),
    };
  }
  const roots = hierarchy.roots.map(project);
  return {
    items: groupParallel ? groupParallelProgress(roots, executionId, locale === "zh-CN" ? "并行与依赖任务" : "Parallel and dependent tasks") : roots,
    errors: hierarchy.errors,
  };
}

export function ExecutionSteps({ executionId, steps, locale, label, orientation = "vertical", needsInput = false, historicalObservation = false, observedAtMs, summarizedDiagnostic, renderOutput, output, titleForStep, groupParallel = true }: {
  groupParallel?: boolean;
  executionId: string;
  steps: ActionStep[];
  locale: Locale;
  label: string;
  orientation?: StatusListOrientation;
  needsInput?: boolean;
  historicalObservation?: boolean;
  observedAtMs?: number;
  summarizedDiagnostic?: ActionStep["diagnostic"];
  output?: ReactNode;
  renderOutput?: (step: ActionStep) => ReactNode;
  titleForStep?: (step: ActionStep) => string | undefined;
}) {
  const { items, errors } = executionProgressNodes({ executionId, steps, locale, needsInput, historicalObservation,
    ...(observedAtMs == null ? {} : { observedAtMs }), ...(summarizedDiagnostic == null ? {} : { summarizedDiagnostic }),
    ...(renderOutput ? { renderOutput } : {}), ...(titleForStep ? { titleForStep } : {}), groupParallel });
  return <ProgressSteps identity={executionId} label={label} locale={locale} orientation={orientation}
    output={output} items={items} errors={errors} />;
}
