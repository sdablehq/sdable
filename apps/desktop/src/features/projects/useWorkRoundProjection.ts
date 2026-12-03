import { useEffect, useMemo, useState } from "react";
import { ordinaryProjectionReadsPaused } from "../../actions/readAdmission";
import { subscribeProjectionSignals, type ProjectionSignal } from "../../actions/subscriptions";
import { getWorkRoundControl, setWorkRoundPlayback, stopChange, type WorkflowControl } from "../../lib/desktop";
import { isNotAdmitted } from "../../lib/lifecycleResult";
import { createProjectionRead } from "../../state/projectionRead";

type RoundScope = { projectId: string; changeId: string; revision: number };
type Play = (commandId: string) => Promise<WorkflowControl | null>;
export type WorkRoundControl = {
  scope?: RoundScope;
  value: WorkflowControl | null;
  awaitingHuman?: boolean | null;
  working?: boolean | null;
  error: unknown;
  busy: boolean;
  stopping: boolean;
  stopError: unknown;
  toggle: (onPlay?: Play) => Promise<void>;
  stopExecution: (commandId?: string) => Promise<void>;
};

export function observesWorkRound(signal: ProjectionSignal, projectId: string, changeId: string) {
  return signal.reason !== "initial"
    && (!signal.projectId || signal.projectId === projectId)
    && (!signal.domain || signal.domain === "change")
    && (!signal.resourceId || signal.resourceId === changeId);
}

export function useWorkRoundProjection(
  projectId: string | null, changeId: string | null, revision: number, stage: string | null, chatVisible = false,
): WorkRoundControl {
  const [value, setValue] = useState<WorkflowControl | null>(null);
  const [working, setWorking] = useState<boolean | null>(null);
  const [awaitingHuman, setAwaitingHuman] = useState<boolean | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [stopping, setStopping] = useState(false);
  const [stopError, setStopError] = useState<unknown>(null);
  const owner = useMemo(() => ({ active: false, listening: false, epoch: 0, controlsDelivered: 0 }), [projectId, changeId]);
  const [resultOwner, setResultOwner] = useState(owner);
  const enabled = !!projectId && !!changeId && (stage === "Running" || chatVisible);

  const reader = useMemo(() => createProjectionRead(
    () => getWorkRoundControl(projectId!, changeId!),
    next => {
      if (!owner.active || next.changeId !== changeId) return;
      setValue(next);
      setError(null);
    },
    cause => { if (owner.active) setError(cause); },
    undefined, () => owner.active && !ordinaryProjectionReadsPaused(), isNotAdmitted,
  ), [owner, projectId, changeId]);

  useEffect(() => {
    owner.active = enabled;
    setResultOwner(owner);
    setValue(null);
    setAwaitingHuman(null);
    setWorking(null);
    setError(null);
    setBusy(false);
    setStopping(false);
    setStopError(null);
    if (!enabled || !projectId || !changeId) return;
    const stop = subscribeProjectionSignals(signal => {
      if (!observesWorkRound(signal, projectId, changeId)) return;
      if (signal.workRoundSummary && signal.projectId === projectId && signal.resourceId === changeId) {
        const update = signal.workRoundSummary;
        const summary = "status" in update ? update.status : update.summary;
        setAwaitingHuman(summary?.awaitingHuman ?? false);
        setWorking(summary?.working ?? false);
      } else if (!signal.domain) {
        setAwaitingHuman(null);
        setWorking(null);
      }
      if (signal.workflowControl?.changeId === changeId) {
        reader.supersede();
        owner.controlsDelivered++;
        const observed = signal.workflowControl;
        setValue(current => current && current.updatedAtMs > observed.updatedAtMs ? current : observed);
        setError(null);
      } else if (!signal.coordinatorOnly) {
        void reader.refresh();
      }
    }, () => {
      owner.listening = true;
      void reader.refresh();
    });
    return () => {
      owner.active = false;
      owner.listening = false;
      owner.epoch++;
      reader.supersede();
      stop();
    };
  }, [owner, reader, enabled, projectId, changeId]);

  useEffect(() => { if (enabled && owner.listening) void reader.refresh(); }, [enabled, owner, reader, revision]);

  async function toggle(onPlay?: Play) {
    if (!projectId || !changeId || !value || !owner.active || busy || value.changeId !== changeId) return;
    const epoch = owner.epoch;
    const delivered = owner.controlsDelivered;
    const playing = !value.playing;
    const commandId = crypto.randomUUID();
    setBusy(true);
    try {
      const next = playing && onPlay ? await onPlay(commandId) : await setWorkRoundPlayback(projectId, changeId, playing, commandId);
      if (!owner.active || owner.epoch !== epoch) return;
      if (!next || next.changeId !== changeId) return;
      reader.supersede();
      setValue(current => {
        if (!current || next.updatedAtMs > current.updatedAtMs) return next;
        if (next.updatedAtMs === current.updatedAtMs && delivered === owner.controlsDelivered) return next;
        return current;
      });
      setError(null);
    } catch (cause) {
      if (owner.active && owner.epoch === epoch) setError(cause);
    } finally {
      if (owner.active && owner.epoch === epoch) setBusy(false);
    }
  }

  async function stopExecution(commandId?: string) {
    if (!projectId || !changeId || !owner.active || stopping) return;
    const epoch = owner.epoch;
    setStopError(null);
    setStopping(true);
    try {
      await stopChange(projectId, changeId, revision, commandId);
      if (!owner.active || owner.epoch !== epoch) return;
      await reader.ensure();
      if (owner.active && owner.epoch === epoch) setStopError(null);
    } catch (cause) {
      if (owner.active && owner.epoch === epoch) setStopError(cause);
    } finally {
      if (owner.active && owner.epoch === epoch) setStopping(false);
    }
  }

  const scope = projectId && changeId ? { projectId, changeId, revision } : undefined;
  if (resultOwner !== owner) return { ...(scope ? { scope } : {}), value: null, error: null, busy: false, stopping: false, stopError: null, toggle, stopExecution };
  return { ...(scope ? { scope } : {}), value, awaitingHuman, working, error, busy, stopping, stopError, toggle, stopExecution };
}
