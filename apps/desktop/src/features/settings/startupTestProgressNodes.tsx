import type { ReactNode } from "react";
import type { ProjectStartupTestRun, SetupTestPhase } from "../../types/runtime";
import { locales, type Translation } from "../../i18n/locales";
import type { ProgressNode } from "../../components/ui/progressNodes";
import { ErrorProjection } from "../../components/ui/ErrorProjection";

export function startupTestProgressNodes(run: ProjectStartupTestRun, running: boolean, t: Translation,
  output: (id: string, text: string) => ReactNode): ProgressNode[] {
  const locale = t === locales["en-US"] ? "en-US" : "zh-CN";
  const zh = locale === "zh-CN";
  const nodesStarted = run.nodes.some(node => node.status != null);
  const allPassed = run.nodes.every(node => node.status === "passed");
  const workspaceFailed = run.status === "failed" && !nodesStarted && run.phase !== "cleanup";
  const workspaceReady = nodesStarted && run.workspacePath != null || run.status === "passed";
  const statusLabel = (status: ProgressNode["status"]) => status === "success" ? t.statusCheckPassed : status === "failed" ? t.statusCheckFailed
    : status === "running" ? t.statusCheckRunning : t.statusCheckPending;
  const workspaceStatus = workspaceReady ? "success" : workspaceFailed ? "failed" : running && !nodesStarted && run.phase !== "cleanup" ? "running" : "pending";
  const items: ProgressNode[] = [{
    id: "workspace", title: t.workspacePreparationTitle, status: workspaceStatus, statusLabel: statusLabel(workspaceStatus),
    dependsOn: [], relations: "known",
    detail: <>{run.workspacePath && <p>{run.workspacePath}</p>}{output("workspace", [run.setupStdout, run.setupStderr].filter(Boolean).join("\n"))}</>,
    ...(!workspaceReady && !nodesStarted ? { summary: t.workspaceTestPhase(run.phase) } : {}),
  }];
  for (const [index, node] of run.nodes.entries()) {
    const id = `service:${node.service.id}`;
    const status = node.status === "passed" ? "success" : node.status === "failed" ? "failed" : node.status === "running" && running ? "running" : "pending";
    const phase: SetupTestPhase = node.phase;
    items.push({
      id, title: node.service.name, status, statusLabel: statusLabel(status), relations: "known",
      dependsOn: [index === 0 ? "workspace" : `service:${run.nodes[index - 1]!.service.id}`],
      summary: node.status == null ? t.statusCheckPending : t.workspaceTestPhase(phase),
      ...(node.status === "running" && !running ? { attention: t.workspaceTestUnsettled } : {}),
      detail: <><p>{node.service.bundle.id} {node.service.bundle.version}</p>
        <p>{zh ? "当前记录只提供最近阶段；更早阶段的独立结果未知。" : "Only the latest phase is recorded; earlier phase outcomes are unknown."}</p>
        {output(id, node.logs)}{node.endpoint && <p>{node.endpoint}</p>}</>,
      diagnostic: node.diagnostic ? <ErrorProjection error={node.diagnostic} locale={locale} compact announce={false} /> : node.error ? <ErrorProjection error={node.error} locale={locale} summary={t.workspaceTestStatus("failed")} compact announce={false} /> : null,
      ...(node.status != null ? { children: [{
        id: `${id}:${phase}`, title: t.workspaceTestPhase(phase), status, statusLabel: statusLabel(status), relations: "unknown",
        detail: node.error ? <p>{node.error}</p> : undefined,
      }] } : {}),
    });
  }
  const refreshObserved = allPassed && run.phase === "readiness" && running;
  const refreshPassed = run.status === "passed" || allPassed && run.phase === "cleanup" && !run.error;
  const refreshStatus = refreshPassed ? "success" : refreshObserved ? "running" : "pending";
  if (refreshObserved || refreshPassed) items.push({
    id: "readiness-recheck", title: zh ? "复查所有服务就绪" : "Recheck all services", status: refreshStatus, statusLabel: statusLabel(refreshStatus),
    dependsOn: run.nodes.map(node => `service:${node.service.id}`), relations: "known",
  });
  const cleanupStatus = run.cleanupComplete ? "success" : running && run.phase === "cleanup" ? "running" : run.finishedAtMs != null ? "failed" : "pending";
  items.push({
    id: "cleanup", title: t.workspaceTestPhase("cleanup"), status: cleanupStatus, statusLabel: statusLabel(cleanupStatus), relations: "unknown",
    summary: zh ? "启动尝试结束后清理；失败时也会执行" : "Clean up after startup attempts, including failures",
    detail: run.cleanupComplete ? <p>{t.startupTestCleanupDone}</p> : output("cleanup", run.error ?? ""),
  });
  return items;
}
