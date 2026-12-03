import { CheckList } from "./CheckList";
import type { CheckItem, CheckReason } from "../../types/checks";
import type { Translation } from "../../i18n/locales";

export function EnvironmentCheckList({ checks, t, compact = false, historical = false }: { checks: readonly CheckItem[]; t: Translation; compact?: boolean; historical?: boolean }) {
  const reason = (value: CheckReason) => {
    switch (value.code) {
      case "nodeUnavailable": return t.environmentNodeUnavailable;
      case "openSpecUnavailable": return t.environmentOpenSpecUnavailable;
      case "serviceUnqualified": return t.environmentServiceUnqualified;
      case "notChecked": return t.environmentNotChecked;
      case "dependencyUnavailable": return t.environmentDependencyUnavailable;
      case "integrationRequired": return t.environmentIntegrationRequired;
      case "permissionRequired": return t.environmentPermissionRequired;
      case "componentMissing": return t.environmentComponentMissing;
      case "executorWaiting": return t.executorWaitingReason;
      case "executorNeedsAction": return t.executorNeedsActionReason;
      default: return t.acceptCheckReasonUnavailable;
    }
  };
  const title = (check: CheckItem) => {
    const id = check.id.split(":").at(-1);
    switch (id) {
      case "node": return t.nodeRuntimeTitle;
      case "openspec": return t.environmentPlanTools;
      case "installation": return t.environmentInstallation;
      case "material": case "installedMaterial": return t.environmentMaterial;
      case "catalog": return t.environmentCatalog;
      case "cleanup": return t.environmentCleanup;
      case "requirements": return t.previewDependencies;
      case "runtime": return t.environmentRuntime;
      case "kernel": return t.environmentKernel;
      case "integration": return t.environmentIntegration;
      case "accessibility": return t.nativePreviewAccessibility;
      case "screenRecording": return t.nativePreviewScreenRecording;
      case "executorWaiting": return t.workRoundExecutorWaiting;
      case "executorNeedsAction": return t.workRoundExecutorNeedsAction;
      default: return t.environmentChecks;
    }
  };
  return <CheckList observationLabel={historical ? t.checksPreviousObservation : undefined} title={title} checks={checks} label={t.environmentChecks} t={t} density={compact ? "compact" : "comfortable"} reason={reason} />;
}
