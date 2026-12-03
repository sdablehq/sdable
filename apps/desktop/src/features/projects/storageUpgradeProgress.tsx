import type { ProgressNode } from "../../components/ui/progressNodes";
import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Locale, Translation } from "../../i18n/locales";
import type { PreparationSnapshot, StorageUpgradeStatus } from "../../types/storage";

export function storageProgressStatus(status: StorageUpgradeStatus): ProgressNode["status"] {
  return status === "active" ? "running" : status === "completed" ? "success" : status;
}

export function storageUpgradeNodes(snapshot: PreparationSnapshot, t: Translation, locale: Locale): ProgressNode[] {
  return (snapshot.objects ?? []).map((object) => {
    const name = t.storageUpgradeObjectName(object.objectId);
    const objectId = `storage:${object.objectId}`;
    return {
      id: objectId,
      title: name,
      status: storageProgressStatus(object.status),
      statusLabel: t.projectOpeningStepStatus(object.status),
      relations: "unknown",
      children: object.steps.map((step, index) => ({
        id: `${objectId}:${step.id}`,
        title: object.steps.length > 1
          ? t.storageUpgradeNumberedStep(index + 1, object.steps.length, t.storageUpgradeStepName(name))
          : t.storageUpgradeStepName(name),
        status: storageProgressStatus(step.status),
        statusLabel: t.projectOpeningStepStatus(step.status),
        relations: "known",
        dependsOn: index === 0 ? [] : [`${objectId}:${object.steps[index - 1]!.id}`],
        detail: <details className="storage-upgrade-technical">
          <DisclosureSummary>{t.storageUpgradeTechnicalDetails}</DisclosureSummary>
          <span>{t.storageUpgradeVersions(step.sourceVersion, step.targetVersion)}</span>
          <code>{step.id}</code>
        </details>,
        diagnostic: step.error ? <ErrorProjection compact error={step.error} fallback={t.unknownError} locale={locale} /> : undefined,
      })),
      detail: <details className="storage-upgrade-technical">
        <DisclosureSummary>{t.storageUpgradeTechnicalDetails}</DisclosureSummary>
        <span>{t.storageUpgradeVersions(object.sourceVersion, object.targetVersion)}</span>
        <span>{t.storageUpgradeCommittedVersion(object.committedVersion)}</span>
        <code>{object.objectId}</code>
      </details>,
      diagnostic: object.error ? <ErrorProjection compact error={object.error} fallback={t.unknownError} locale={locale} /> : undefined,
    };
  });
}
