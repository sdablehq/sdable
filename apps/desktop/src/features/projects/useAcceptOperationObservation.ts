import { useEffect, useRef, useState } from "react";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { invoke } from "../../lib/desktopInvoke";
import type { AcceptObservation } from "../../types/acceptObservation";
import type { ActionExecution } from "../../types/action";
import type { AcceptExecution, ChangeStage } from "../../types/change";
import type { AcceptTarget } from "./AcceptInteraction";

type Scope = { projectId: string; changeId: string; executionId?: string | null; commandId?: string | null };
type AcceptOperationObservation = {
  actionExecution: ActionExecution | null;
  receipt: AcceptObservation | null;
  active: AcceptExecution | null;
  stage: ChangeStage | null;
  recovery: (AcceptTarget & { recoveryBasis: string }) | null;
  receiptDiagnostic: unknown;
};
type Read = { value: AcceptOperationObservation | null; error: unknown; loading: boolean };
export type AcceptOperationRead = Read & { retry: () => void };

const initial: Read = { value: null, error: null, loading: true };

export function useAcceptOperationObservation(scope: Scope | null): AcceptOperationRead {
  const { projectId, changeId, executionId, commandId } = scope ?? {};
  const identity = JSON.stringify([projectId, changeId, executionId, commandId]);
  const [state, setState] = useState<{ identity: string; read: Read }>();
  const refresh = useRef<() => void>(() => {});
  useEffect(() => {
    if (!projectId || !changeId) return;
    let live = true;
    let running = false;
    let dirty = true;
    const read = () => {
      if (!live || running || !dirty || ordinaryProjectionReadsPaused()) return;
      dirty = false;
      running = true;
      setState(previous => ({ identity, read: { ...(previous?.identity === identity ? previous.read : initial), loading: true } }));
      void invoke<AcceptOperationObservation>("get_accept_operation_observation", {
        projectId, changeId, executionId: executionId ?? null, commandId: commandId ?? null,
      }, { reportFailure: false }).then(value => {
        if (live) setState({ identity, read: { value, error: null, loading: false } });
      }).catch(error => {
        if (live) setState(previous => ({ identity, read: { value: previous?.identity === identity ? previous.read.value : null, error, loading: false } }));
      }).finally(() => { running = false; read(); });
    };
    const retry = () => { dirty = true; read(); };
    refresh.current = retry;
    const unsubscribe = subscribeProjectionSignals(signal => {
      if (signal.reason === "invalidation" && signal.domain === "change"
        && signal.projectId === projectId && (!signal.resourceId || signal.resourceId === changeId)
        && !signal.coordinatorOnly && !signal.workflowControl) retry();
    });
    const resume = subscribeReadAdmission(read);
    read();
    return () => { live = false; unsubscribe(); resume(); };
  }, [projectId, changeId, executionId, commandId, identity]);
  return { ...(state?.identity === identity ? state.read : initial), retry: () => refresh.current() };
}
