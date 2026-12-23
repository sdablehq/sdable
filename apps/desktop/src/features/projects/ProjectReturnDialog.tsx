import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ProgressDialog } from "../../components/ui/ProgressDialog";
import { ProgressSteps } from "../../components/ui/ProgressSteps";
import type { ProgressNode } from "../../components/ui/progressNodes";
import type { Locale, Translation } from "../../i18n/locales";
import type { PreparationSnapshot } from "../../types/storage";
import { projectReturnSnapshotFailed, type ProjectReturnState } from "./useProjectReturn";
import { storageProgressStatus } from "./storageUpgradeProgress";

type Props = {
  request: ProjectReturnState | null;
  snapshot: PreparationSnapshot | null;
  failed: boolean;
  errors: readonly unknown[];
  locale: Locale;
  t: Translation;
  onRetry: () => void;
  onReadAgain: () => void;
};

type StepState = "active" | "completed" | "failed" | "pending";

function returnNodes(snapshot: PreparationSnapshot | null, t: Translation): ProgressNode[] {
  const close = snapshot?.projectClose ?? null;
  const failed = projectReturnSnapshotFailed(snapshot);
  const completed = snapshot?.status === "closed" && snapshot.lifecyclePhase === "Inactive";
  const failedPhase = close?.failedPhase ?? (snapshot?.lifecyclePhase === "Closing" ? "closing" : "quiescing");
  let settle: StepState;
  let closeStep: StepState;
  if (completed) {
    settle = "completed";
    closeStep = "completed";
  } else if (failed) {
    settle = failedPhase === "closing" ? "completed" : "failed";
    closeStep = failedPhase === "closing" ? "failed" : "pending";
  } else if (snapshot?.lifecyclePhase === "Closing" || close?.state === "closing") {
    settle = "completed";
    closeStep = "active";
  } else {
    settle = "active";
    closeStep = "pending";
  }
  return [
    {
      id: "return:settle",
      title: t.projectReturnSettleStep,
      status: storageProgressStatus(settle),
      statusLabel: t.projectOpeningStepStatus(settle),
      relations: "known",
      dependsOn: [],
    },
    {
      id: "return:close",
      title: t.projectReturnCloseStep,
      status: storageProgressStatus(closeStep),
      statusLabel: t.projectOpeningStepStatus(closeStep),
      relations: "known",
      dependsOn: ["return:settle"],
    },
  ];
}

export function ProjectReturnDialog({ request, snapshot, failed, errors, locale, t, onRetry, onReadAgain }: Props) {
  if (!request) return null;
  const nodes = returnNodes(snapshot, t);
  return <ProgressDialog
    title={failed ? t.projectReturnFailedTitle : t.projectReturnProgressTitle}
    context={request.projectName}
    busy={!failed}
    closeLabel={t.close}
    dismissible={false}
    onClose={() => {}}
    actions={failed
      ? <ActionGroup
          secondary={<ActionButton purpose="assist" onClick={onReadAgain}>{t.projectReturnReadAgain}</ActionButton>}
          primary={<ActionButton purpose="manage" onClick={onRetry}>{t.retry}</ActionButton>} />
      : undefined}
  >
    {snapshot
      ? <ProgressSteps
          identity={`project-return:${request.projectId}:${request.activationRequestId}:${request.requestId}`}
          items={nodes}
          locale={locale}
          label={t.projectReturnProgressTitle} />
      : <p role="status">{t.projectReturnUnavailable}</p>}
    {errors.map((error, index) => <ErrorProjection key={index} error={error} fallback={t.unknownError} title={t.projectReturnReadFailed} locale={locale} />)}
  </ProgressDialog>;
}
