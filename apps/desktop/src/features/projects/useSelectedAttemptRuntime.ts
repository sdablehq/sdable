import { useEffect, type SetStateAction } from "react";
import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import { previewActivityIdentity, retainPreviewActivity } from "../../state/project/previewActivity";
import { selectPreviewService } from "../../lib/attemptServices";
import type { Attempt } from "../../types/change";
import type { AttemptServiceBinding, RegisteredPreviewCapture } from "../../types/runtime";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { invoke } from "../../lib/desktop";
import { isNotAdmitted } from "../../lib/lifecycleResult";
import { createProjectionRead } from "../../state/projectionRead";
import { previewServiceSnapshot, serviceReadIsCurrent } from "../../state/project/serviceProjection";

type SelectedAttemptRuntimeInput = { desktop: boolean; projectId: string | null; selectedAttempt: Attempt | null; previewEnabled: boolean; visible?: boolean; historyChangeId?: string | null };
type AttemptPreviewFacts = { attemptServices: AttemptServiceBinding[]; previewCaptures: RegisteredPreviewCapture[] };

export function useSelectedAttemptRuntime({ desktop, projectId, selectedAttempt, previewEnabled, visible = false, historyChangeId = null }: SelectedAttemptRuntimeInput) {
  const scope = useProjectScope(projectId);
  const workspace = useWorkspaceOwner();
  const attemptId = selectedAttempt?.id ?? "";
  const changeId = selectedAttempt?.changeId;
  useEffect(() => {
    if (!desktop || !projectId || !historyChangeId && (!visible || !attemptId || !changeId)) return;
    let active = true;
    const needed = () => active;
    const reader = createProjectionRead(
      async () => {
        const servicesAreCurrent = serviceReadIsCurrent(scope, changeId);
        const target = historyChangeId ? { captureChangeId: historyChangeId } : { attemptId };
        const facts = await invoke<AttemptPreviewFacts>("get_project_related_projection", { projectId, domain: "preview", ...target });
        return { facts, servicesAreCurrent };
      },
      ({ facts, servicesAreCurrent }) => {
        if (!active) return;
        const ownsCapture = (capture: RegisteredPreviewCapture) => capture.projectId === projectId && (historyChangeId
          ? capture.changeId === historyChangeId
          : capture.attemptId === attemptId && capture.changeId === changeId);
        scope.store.setState(state => ({
          facts: {
            ...state.facts,
            attemptServices: !historyChangeId && changeId && servicesAreCurrent() ? previewServiceSnapshot(scope, state.facts.attemptServices,
              facts.attemptServices.filter(binding => binding.attemptId === attemptId && binding.changeId === changeId),
              { changeId, attemptId, basisDigest: null }) : state.facts.attemptServices,
            captures: [...state.facts.captures.filter(capture => !ownsCapture(capture)),
              ...facts.previewCaptures.filter(ownsCapture)],
          },
        }));
      },
      () => {  },
      () => scope.holdRequest(),
      () => !ordinaryProjectionReadsPaused(),
      isNotAdmitted,
    );
    const stopSignals = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.projectId && signal.projectId !== projectId ||
        signal.domain && signal.domain !== "preview") return;
      void reader.refresh(needed);
    }, () => { void reader.refresh(needed); });
    const stopAdmission = subscribeReadAdmission(() => { void reader.resume(needed); });
    return () => { active = false; reader.supersede(); stopSignals(); stopAdmission(); };
  }, [scope, desktop, visible, projectId, attemptId, changeId, historyChangeId]);
  const attemptServices = useStore(scope.store, data => data.facts.attemptServices);
  const selectedPreviewServiceId = useWorkspaceValue(projectId, state => state.previewServiceIds[attemptId] ?? null);
  const setSelectedPreviewServiceId = (value: SetStateAction<string | null>) => workspace.selectPreviewService(projectId ?? "", attemptId, value);
  const registeredPreviewCaptures = useStore(scope.store, data => data.facts.captures);
  const selectedAttemptService = previewEnabled ? selectPreviewService(attemptServices, selectedAttempt?.id ?? null, selectedPreviewServiceId) : null;
  const selectedAttemptServices = selectedAttempt ? attemptServices.filter(binding => binding.attemptId === selectedAttempt.id) : [];
  const activityId = selectedAttemptService ? previewActivityIdentity(selectedAttemptService) : "";
  const activity = useStore(scope.store, data => data.operations.activities[activityId]);
  const capturePending = useStore(scope.store, data => data.operations.tasks[`capture:${activityId}`]?.pending ?? false);
  const previewRefreshing = useStore(scope.store, data => data.operations.tasks.previewRefresh?.pending ?? false);
  useEffect(() => {
    if (previewEnabled && selectedPreviewServiceId && !selectedAttemptServices.some(binding => binding.serviceId === selectedPreviewServiceId && binding.preview)) {
      setSelectedPreviewServiceId(null);
    }
  }, [scope, previewEnabled, attemptId, selectedPreviewServiceId, attemptServices]);
  useEffect(() => desktop && selectedAttemptService ? retainPreviewActivity(scope, selectedAttemptService) : undefined,
    [desktop, scope, activityId]);
  return {
    attemptServices, selectedPreviewServiceId, setSelectedPreviewServiceId, previewRefreshing,
    capturingPreview: capturePending || Boolean(activity?.automation && activity.automation !== "viewer"),
    previewActivityKnown: activity !== undefined, previewTakeoverPending: Boolean(activity?.takeoverPending),
    registeredPreviewCaptures, selectedAttemptCaptures: registeredPreviewCaptures.filter(item => item.attemptId === attemptId),
    selectedAttempt, selectedAttemptServices, selectedAttemptService,
  };
}
