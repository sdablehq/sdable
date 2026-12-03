import type { ProgressNode } from "../../components/ui/progressNodes";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Locale, Translation } from "../../i18n/locales";
import type { PreparationSnapshot } from "../../types/storage";
import type { ProjectOpeningIdentity, ProjectOpeningRead } from "./projectOpeningRead";
import { storageProgressStatus, storageUpgradeNodes } from "./storageUpgradeProgress";

type ReadResults = Partial<Record<ProjectOpeningRead, { status: "completed" | "failed"; error: unknown | null }>>;
type OpeningProgressFacts = {
  preparation: PreparationSnapshot | null;
  dataReady: boolean;
  hasSetup: boolean;
  reads: ReadResults;
  locale: Locale;
  t: Translation;
};

export function projectOpeningProgressIdentity(identity: ProjectOpeningIdentity): string {
  return JSON.stringify([identity.projectId, identity.sourcePath, identity.managementPath, identity.attempt]);
}

export function projectOpeningRemovalLabel(snapshot: PreparationSnapshot | null, locale: Locale): string | null {
  const zh = locale === "zh-CN";
  if (snapshot?.status === "removed") return zh ? "项目已移除" : "Project removed";
  if (snapshot?.phase !== "Remove") return null;
  return snapshot.status === "blocked" ? zh ? "恢复项目移除失败" : "Project removal recovery failed"
    : zh ? "正在恢复项目移除" : "Resuming project removal";
}

export function projectClosingLabel(snapshot: PreparationSnapshot | null, locale: Locale): string | null {
  const zh = locale === "zh-CN";
  if (snapshot?.phase === "Remove") return null;
  if (snapshot?.lifecyclePhase === "Quiescing") return snapshot.status === "blocked"
    ? (zh ? "项目工作收束失败" : "Project work settlement failed")
    : (zh ? "正在收束项目工作" : "Settling project work");
  if (snapshot?.lifecyclePhase === "Closing") return snapshot.status === "blocked"
    ? (zh ? "项目关闭失败" : "Project closure failed")
    : (zh ? "正在关闭项目" : "Closing project");
  if (snapshot?.status === "closed" && snapshot.lifecyclePhase === "Inactive") return zh ? "项目已关闭" : "Project closed";
  return null;
}

export function projectOpeningNodes({ preparation, dataReady, hasSetup, reads, locale, t }: OpeningProgressFacts): ProgressNode[] {
  const zh = locale === "zh-CN";
  const closingLabel = projectClosingLabel(preparation, locale);
  if (preparation && closingLabel) {
    const status = preparation.status === "blocked" ? "failed" : preparation.status === "closed" ? "completed" : "active";
    return [{ id: "opening:closing", title: closingLabel, relations: "known", dependsOn: [],
      status: storageProgressStatus(status), statusLabel: t.projectOpeningStepStatus(status),
      diagnostic: preparation.error ? <ErrorProjection error={preparation.error} locale={locale} compact /> : undefined }];
  }
  const removalLabel = projectOpeningRemovalLabel(preparation, locale);
  if (preparation && removalLabel) {
    const status = preparation.status === "removed" ? "completed" : preparation.status === "blocked" ? "failed"
      : preparation.status === "preparing" ? "active" : "pending";
    return [{ id: "opening:removal", title: removalLabel, relations: "known", dependsOn: [],
      status: storageProgressStatus(status), statusLabel: t.projectOpeningStepStatus(status),
      diagnostic: preparation.error ? <ErrorProjection error={preparation.error} locale={locale} compact /> : undefined }];
  }
  const dataId = "opening:preparation";
  const activationId = "opening:activation";
  const setupId = "opening:setup";
  function readNode(read: ProjectOpeningRead, id: string, title: string, started: boolean, dependsOn: string[]): ProgressNode {
    const result = reads[read];
    const status = result?.status ?? (started ? "active" : "pending");
    return {
      id, title, status: storageProgressStatus(status), statusLabel: t.projectOpeningStepStatus(status),
      relations: "known", dependsOn,
      diagnostic: result?.error != null ? <ErrorProjection error={result.error} locale={locale} compact /> : undefined,
    };
  }

  const dataCompleted = dataReady || preparation?.lifecyclePhase === "Activating" || preparation?.lifecyclePhase === "Active";
  const dataStatus = dataCompleted ? "completed" : preparation?.status === "blocked" ? "failed"
    : preparation?.status === "preparing" ? "active" : "pending";
  const data: ProgressNode = {
    id: dataId, title: t.projectOpeningData,
    status: storageProgressStatus(dataStatus), statusLabel: t.projectOpeningStepStatus(dataStatus),
    relations: "known", dependsOn: [],
    ...(preparation?.objects?.length ? { children: storageUpgradeNodes(preparation, t, locale) } : {}),
    diagnostic: !dataCompleted && preparation?.error ? <ErrorProjection error={preparation.error} locale={locale} compact /> : undefined,
  };
  const activationStatus = dataReady ? "completed" : preparation?.lifecyclePhase === "Activating"
    ? preparation.status === "blocked" ? "failed" : "active" : "pending";
  const activation: ProgressNode = {
    id: activationId, title: zh ? "启用项目" : "Activate project", relations: "known", dependsOn: [dataId],
    status: storageProgressStatus(activationStatus), statusLabel: t.projectOpeningStepStatus(activationStatus),
    diagnostic: activationStatus === "failed" && preparation?.error ? <ErrorProjection error={preparation.error} locale={locale} compact /> : undefined,
  };
  return [data, activation, ...(hasSetup ? [readNode("setup", setupId, t.projectOpeningSetup, dataReady, [activationId])] : [])];
}
