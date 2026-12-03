import { useEffect } from "react";
import { useStore } from "zustand";
import { subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { invoke } from "../../lib/desktopInvoke";
import { emptyContentRead } from "../../state/project/contentData";
import { readContent, retainContent } from "../../state/project/contentReads";
import { useProjectScope } from "../../state/project/useProjectStore";
import type { Change } from "../../types/change";
import type { ChangeVerificationRead } from "../../types/projection";

const emptyVerification = emptyContentRead<ChangeVerificationRead>();

export function useChangeVerification(change: Change | null, detailOpen: boolean, visible: boolean) {
  const projectId = change?.projectId;
  const changeId = change?.id;
  const revision = change?.revision;
  const basis = JSON.stringify([revision, change?.attemptId, change?.candidateBasis]);
  const scope = useProjectScope(projectId ?? null);
  const read = useStore(scope.store, state => changeId
    ? state.content.changeVerification[changeId] ?? emptyVerification : emptyVerification);

  function load(force = false) {
    if (!visible || !projectId || !changeId || revision === undefined) return;
    void readContent(scope, "changeVerification", changeId, basis,
      () => invoke<ChangeVerificationRead>("get_change_verification", { projectId, changeId, revision }, { reportFailure: false }), force);
  }

  useEffect(() => {
    if (!detailOpen || !changeId) return;
    return retainContent(scope, "changeVerification", changeId);
  }, [scope, changeId, detailOpen]);

  useEffect(() => {
    if (!detailOpen || !projectId || !changeId || revision === undefined) return;
    const resume = subscribeReadAdmission(() => load());
    const unsubscribe = subscribeProjectionSignals(signal => {
      if (signal.reason === "initial" || signal.coordinatorOnly || signal.workflowControl || signal.workRoundSummary) return;
      if (signal.projectId && signal.projectId !== projectId || signal.resourceId && signal.resourceId !== changeId) return;
      if (signal.domain && signal.domain !== "change") return;
      if (visible) load(true);
      else scope.store.setState(state => {
        const current = state.content.changeVerification[changeId];
        if (!current?.loaded) return state;
        return { content: { ...state.content, changeVerification: {
          ...state.content.changeVerification, [changeId]: { ...current, loaded: false },
        } } };
      });
    });
    load();
    return () => { unsubscribe(); resume(); };
  }, [scope, projectId, changeId, revision, basis, detailOpen, visible]);

  const result = detailOpen && read.basis === basis ? read.value : null;
  return { value: result?.projection ?? null, diagnostic: result?.diagnostic, error: read.error, retry: () => load(true) };
}
