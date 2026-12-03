import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import type { ProjectionSignal } from "../../actions/subscriptions";
import { preflightAccept, prepareAccept, discardAcceptPreparation } from "../../lib/desktop";
import { reportError } from "../../lib/errorReporting";
import { blockedAction, errorPresentation } from "../../lib/errors";
import { ERROR_CODES } from "../../lib/errorCatalog";
import type { Translation } from "../../i18n/locales";
import type { AcceptExecution, AcceptPreparation, AcceptPreflight, ChangeSummary } from "../../types/change";
import { AcceptBasisChangeDialog } from "./AcceptBasisChangeDialog";
import { AcceptFlowLease } from "./AcceptFlowLease";
import type { ChangeLifecycleOperation, ChangeLifecycleOperationMap } from "./changeLifecycle";
import { isGitMaterialChange } from "../../lib/lifecycleResult";
import type { CardActionFeedback } from "./cardActionFeedback";

export type AcceptTarget = Pick<ChangeSummary, "projectId" | "id" | "revision"> & { recoveryBasis?: string };
const keyFor = (target: AcceptTarget) => JSON.stringify([target.projectId, target.id, target.revision, target.recoveryBasis]);
function observedMaterialChange(result: AcceptPreflight | null) {
  if (result?.checks.some(item => item.state.status === "settled" && item.state.conclusion.kind === "failed")) return null;
  const check = result?.checks.find(item => item.state.status === "settled"
    && item.state.conclusion.kind === "blocked" && item.state.conclusion.reason.code === "gitMaterialChanged");
  return check?.state.status === "settled" && check.state.conclusion.kind === "blocked"
    ? { kind: "gitMaterialChanged" as const, detail: check.state.conclusion.reason.message } : null;
}

type Observation = { target: AcceptTarget; users: number; serial: number; result: AcceptPreflight | null; failed: boolean; checking: boolean; clickChecking: boolean; error: unknown; invalidated: boolean; deferred: boolean; phase: string };
type Inputs = {
  t: Translation;
  desktop: boolean;
  projectId: string | null;
  operations: ChangeLifecycleOperationMap;
  executionFor: (target: AcceptTarget) => AcceptExecution | null;
  observationPhaseFor?: (target: AcceptTarget) => string;
  begin: (id: string, operation: ChangeLifecycleOperation) => boolean;
  finish: (id: string, operation: ChangeLifecycleOperation) => void;
  dispatch: (target: AcceptTarget, preflight: AcceptPreflight, preparationId?: string) => Promise<void>;
  canRework?: (target: AcceptTarget, preflight: AcceptPreflight) => boolean;
  rework?: (target: AcceptTarget) => void;
};

export type AcceptChangeFlow = {
  target: AcceptTarget; preflight: AcceptPreflight; preparation: AcceptPreparation | null;
  busy: boolean; accepting: boolean; error: unknown; canCheck: boolean; release: () => void;
  dispatch: Inputs["dispatch"];
};

export class AcceptInteractionOwner {
  private readonly observations = new Map<string, Observation>();
  private readonly clicks = new Set<string>();
  private readonly dispatched = new Set<string>();
  private scopeGeneration = 0;
  flow: AcceptChangeFlow | null = null;
  constructor(private inputs: () => Inputs, private changed: () => void,
    private query = (projectId: string, changeId: string) => preflightAccept(projectId, changeId, false)) {}

  private entry(target: AcceptTarget) {
    const key = keyFor(target);
    let entry = this.observations.get(key);
    if (!entry) {
      entry = { target, users: 0, serial: 0, result: null, failed: false, checking: false, clickChecking: false, error: null, invalidated: false, deferred: false, phase: this.phase(target) };
      this.observations.set(key, entry);
    }
    return entry;
  }

  enter = (target: AcceptTarget, read = true) => {
    const entry = this.entry(target);
    entry.users++;
    const flow = this.flow;
    if (flow && !flow.accepting && flow.canCheck && flow.target.projectId === target.projectId
      && flow.target.id === target.id && flow.target.revision !== target.revision) {
      flow.canCheck = false;
      flow.error = null;
      void this.discard(flow);
      this.changed();
    }
    if (read) void this.refresh(target).catch(() => undefined);
    return () => {
      entry.users--;
      if (!entry.users && !this.clicks.has(`${target.projectId}:${target.id}`)) {
        entry.serial++;
        this.observations.delete(keyFor(target));
      }
    };
  };

  synchronize() {
    for (const entry of this.observations.values()) {
      const phase = this.phase(entry.target);
      if (phase === entry.phase) continue;
      entry.phase = phase;
      entry.serial++;
      const retainedChange = phase === "qualification" && isGitMaterialChange(entry.error);
      entry.result = null; entry.failed = false; entry.checking = false; entry.deferred = false;
      if (!retainedChange) entry.error = null;
      if (phase === "qualification" && entry.users && !retainedChange) void this.refresh(entry.target).catch(() => undefined);
    }
  }

  private phase(target: AcceptTarget) {
    const input = this.inputs();
    if (input.projectId !== target.projectId) return "otherProject";
    if (this.dispatched.has(`${target.projectId}:${target.id}`)) return "commandPending";
    return input.observationPhaseFor?.(target) ?? (input.executionFor(target) ? "execution" : "qualification");
  }

  private localReason(target: AcceptTarget, ownClick = false) {
    const input = this.inputs();
    if (!ownClick && this.phase(target) !== "qualification") return input.t.acceptOperationPending;
    if (!ownClick && (this.clicks.has(`${target.projectId}:${target.id}`)
      || input.projectId === target.projectId && input.operations[target.id])) return input.t.acceptOperationPending;
    return null;
  }

  isExecuting = (target: AcceptTarget): boolean => {
    const input = this.inputs();
    return input.projectId === target.projectId
      && (this.dispatched.has(`${target.projectId}:${target.id}`) || input.executionFor(target) !== null);
  };

  decision = (target: AcceptTarget) => {
    const phase = this.phase(target);
    const observation = this.observations.get(keyFor(target));
    const entry = phase === "qualification" ? observation : undefined;
    const clickChecking = (phase === "qualification" || phase === "commandPending") && observation?.clickChecking;
    const { t } = this.inputs();
    const reason = this.localReason(target) ?? (isGitMaterialChange(entry?.error) ? null : entry?.failed ? `${t.acceptPreflightUnavailable} ${errorPresentation(entry.error, t.unknownError).summary}`
      : entry?.invalidated ? entry.checking ? t.acceptPreflightChecking : t.acceptBasisInvalidated
      : !entry?.result ? t.acceptPreflightChecking
      : !entry.result.eligible ? entry.result.blockers.map(t.acceptPreflightBlocker).join(" · ") || t.acceptPreflightUnavailable
      : null);
    return { eligible: reason === null && !isGitMaterialChange(entry?.error), reason, checking: Boolean(entry?.checking || clickChecking), retry: Boolean(entry && !entry.checking && !entry.deferred && entry.failed), historical: Boolean(entry?.failed && entry.result), error: entry?.error ?? null, preflight: entry?.result ?? null };
  };

  private validate(target: AcceptTarget, result: AcceptPreflight) {
    if (result.projectId !== target.projectId || result.changeId !== target.id || result.revision !== target.revision
      || result.eligible && !result.acceptanceBasis
      || target.recoveryBasis && (result.operation !== "recover" || result.acceptanceBasis !== target.recoveryBasis)) {
      return null;
    }
    return result;
  }

  private rejectStaleClick(entry: Observation, feedback?: CardActionFeedback) {
    entry.result = null;
    entry.failed = false; entry.error = null;
    entry.invalidated = true;
    const message = this.inputs().t.acceptBasisChanged;
    const reason = blockedAction(ERROR_CODES.changeStaleRevision, message, { target: entry.target });
    if (feedback) feedback({ kind: "failure", reason });
    else reportError(reason, { title: message });
  }

  private async checkForClick(target: AcceptTarget) {
    const entry = this.entry(target);
    entry.serial++;
    entry.checking = false; entry.clickChecking = true; this.changed();
    try {
      return this.validate(target, await this.query(target.projectId, target.id));
    } finally {
      entry.serial++;
      entry.checking = false; entry.clickChecking = false; this.changed();
    }
  }

  refresh = async (target: AcceptTarget) => {
    const entry = this.entry(target);
    if (this.phase(target) !== "qualification") { this.synchronize(); return; }
    entry.phase = "qualification";
    if (ordinaryProjectionReadsPaused()) { entry.deferred = true; this.changed(); return; }
    entry.deferred = false;
    const serial = ++entry.serial;
    entry.checking = true; this.changed();
    try {
      if (!this.inputs().desktop) throw new Error(this.inputs().t.desktopShellMissing);
      const result = this.validate(target, await this.query(target.projectId, target.id));
      if (entry.serial === serial && this.observations.get(keyFor(target)) === entry && this.phase(target) === "qualification") { entry.result = result; entry.checking = false; entry.failed = false; entry.error = observedMaterialChange(result); entry.invalidated = result === null; this.changed(); }
    } catch (error) {
      if (entry.serial !== serial || this.observations.get(keyFor(target)) !== entry || this.phase(target) !== "qualification") return;
      entry.checking = false; entry.failed = true; entry.error = error; this.changed();
      reportError(error);
      throw error;
    }
  };

  retryDeferred() {
    if (ordinaryProjectionReadsPaused()) return;
    for (const entry of this.observations.values()) {
      if (entry.users && entry.deferred) void this.refresh(entry.target).catch(() => undefined);
    }
  }

  invalidate(signal: ProjectionSignal) {
    if (signal.reason !== "invalidation" || signal.domain !== "change" || signal.projectId === null) return;
    for (const entry of this.observations.values()) {
      if (!entry.users || signal.projectId !== entry.target.projectId
        || signal.resourceId !== null && signal.resourceId !== entry.target.id) continue;
      if (signal.resourceId === entry.target.id) { entry.result = null; entry.failed = false; entry.error = null; entry.invalidated = true; this.changed(); }
      void this.refresh(entry.target).catch(() => undefined);
    }
  }

  acceptFromCard = async (target: AcceptTarget, stillNeeded: () => boolean, feedback: CardActionFeedback) => {
    const release = this.enter(target, false);
    try { await this.accept(target, { stillNeeded, feedback }); }
    finally { release(); }
  };

  accept = async (target: AcceptTarget, card?: { stillNeeded: () => boolean; feedback: CardActionFeedback }) => {
    const generation = this.scopeGeneration;
    const entry = this.entry(target);
    const presented = entry.result;
    const clickKey = `${target.projectId}:${target.id}`;
    const input = this.inputs();
    if (card && !card.stillNeeded()) return;
    if (this.flow || this.clicks.has(clickKey)
      || (card ? this.localReason(target) : !this.decision(target).eligible || !presented?.acceptanceBasis)
      || !input.begin(target.id, "accept")) {
      card?.feedback({ kind: "failure", reason: input.t.acceptOperationPending });
      return;
    }
    this.clicks.add(clickKey);
    this.changed();
    let handedToDialog = false;
    const { dispatch, finish } = input;
    try {
      const current = await this.checkForClick(target);
      if (generation !== this.scopeGeneration || card && !card.stillNeeded()) return;
      if (!current) { this.rejectStaleClick(entry, card?.feedback); return; }
      const observedBasis = entry.result?.acceptanceBasis;
      entry.serial++;
      entry.result = current;
      entry.failed = false; entry.error = null;
      entry.invalidated = false;
      this.changed();
      const changedRevision = [...this.observations.values()].some(other => other.users > 0
        && other.target.projectId === target.projectId && other.target.id === target.id
        && other.target.revision !== target.revision);
      if (changedRevision) { this.rejectStaleClick(entry, card?.feedback); return; }
      if (!current.eligible) {
        const reason = observedMaterialChange(current);
        if (reason) {
          entry.error = reason;
          card?.feedback({ kind: "failure", reason });
        } else card?.feedback({ kind: "accept", preflight: current });
        return;
      }
      if (!card && (current.acceptanceBasis !== presented?.acceptanceBasis || current.operation !== presented?.operation
        || observedBasis && observedBasis !== presented?.acceptanceBasis)) {
        if (presented?.destinationObservation?.head && current.destinationObservation?.head
          && presented.destinationObservation.head !== current.destinationObservation.head) {
          entry.error = { kind: "gitMaterialChanged" };
          this.changed();
        } else this.rejectStaleClick(entry);
        return;
      }
      if (current.operation === "accept" && current.basisChanges) {
        if (this.flow) return;
        handedToDialog = true;
        this.flow = { target, preflight: current, preparation: null, busy: false, accepting: false, error: null, canCheck: true, dispatch,
          release: () => { this.clicks.delete(clickKey); finish(target.id, "accept"); this.changed(); } };
        this.changed();
        return;
      }
      ++entry.serial;
      this.dispatched.add(clickKey);
      this.changed();
      await dispatch(target, current);
    } catch (error) {
      entry.failed = true; entry.error = error;
      if (card && (!this.dispatched.has(clickKey) || isGitMaterialChange(error))) {
        card.feedback({ kind: "failure", reason: error });
        return;
      }
      reportError(error);
      throw error;
    } finally {
      if (!handedToDialog) { entry.serial++; this.dispatched.delete(clickKey); this.clicks.delete(clickKey); finish(target.id, "accept"); }
      if (!entry.users && this.observations.get(keyFor(target)) === entry) this.observations.delete(keyFor(target));
      this.changed();
    }
  };
  private async discard(flow: AcceptChangeFlow) {
    const id = flow.preparation?.preparationId;
    flow.preparation = null;
    if (id) try { await discardAcceptPreparation(flow.target.projectId, flow.target.id, id); }
    catch (error) { reportError(error); }
  }

  closeFlow = () => {
    const flow = this.flow;
    if (!flow || flow.accepting) return;
    this.flow = null;
    flow.release();
    void this.discard(flow);
    this.changed();
  };

  withdrawUnsubmitted = () => { this.scopeGeneration++; this.closeFlow(); };

  canReworkFlow = () => Boolean(this.flow && !this.flow.busy && this.inputs().canRework?.(this.flow.target, this.flow.preflight));
  reworkFlow = () => {
    if (!this.canReworkFlow() || !this.flow) return;
    const target = this.flow.target;
    this.closeFlow();
    this.inputs().rework?.(target);
  };

  private flowBasisCurrent(flow: AcceptChangeFlow) {
    const changedRevision = [...this.observations.values()].some(other => other.users > 0
      && other.target.projectId === flow.target.projectId && other.target.id === flow.target.id
      && other.target.revision !== flow.target.revision);
    const observation = this.observations.get(keyFor(flow.target));
    const observed = observation?.result;
    if (changedRevision || observation?.failed || observation?.invalidated || this.localReason(flow.target, true)
      || observed && (!observed.eligible || observed.operation !== "accept" || observed.acceptanceBasis !== flow.preflight.acceptanceBasis)) {
      flow.canCheck = false;
      return false;
    }
    return true;
  }

  checkFlow = async () => {
    const flow = this.flow;
    if (!flow || flow.busy || !flow.canCheck) return;
    flow.busy = true; flow.error = null; this.changed();
    try {
      if (!this.flowBasisCurrent(flow)) return;
      await this.discard(flow);
      const result = await prepareAccept(flow.target.projectId, flow.target.id, flow.target.revision, flow.preflight.acceptanceBasis!);
      if (result.projectId !== flow.target.projectId || result.changeId !== flow.target.id
        || result.revision !== flow.target.revision || result.acceptanceBasis !== flow.preflight.acceptanceBasis) {
        flow.canCheck = false;
        if (result.projectId === flow.target.projectId && result.changeId === flow.target.id) {
          flow.preparation = result; await this.discard(flow);
        }
        return;
      }
      flow.preparation = result;
      if (this.flow !== flow) { await this.discard(flow); return; }
      if (!this.flowBasisCurrent(flow)) await this.discard(flow);
    } catch (error) {
      flow.error = error; reportError(error);
      await this.discard(flow);
      this.flowBasisCurrent(flow);
    }
    finally { flow.busy = false; this.changed(); }
  };

  confirmFlow = async () => {
    const flow = this.flow;
    const prepared = flow?.preparation;
    if (!flow || flow.busy || !flow.canCheck || !prepared?.preparationId || prepared.conflicts.length) return;
    flow.busy = true; flow.accepting = true; flow.error = null; this.changed();
    try {
      if (!this.flowBasisCurrent(flow)) return;
      const entry = this.entry(flow.target);
      entry.serial++;
      this.dispatched.add(`${flow.target.projectId}:${flow.target.id}`);
      this.changed();
      await flow.dispatch(flow.target, flow.preflight, prepared.preparationId);
      this.flow = null; flow.release();
    } catch (error) {
      flow.error = error; reportError(error); flow.canCheck = false;
      await this.discard(flow);
      try {
        const current = await this.checkForClick(flow.target);
        const observation = this.entry(flow.target);
        observation.result = current; observation.failed = false; observation.error = null; observation.invalidated = current === null;
        flow.canCheck = current !== null && current.operation === "accept" && current.eligible && Boolean(current.basisChanges)
          && current.acceptanceBasis === flow.preflight.acceptanceBasis;
        if (flow.canCheck && current) flow.preflight = current;
      } catch (readError) { reportError(readError); }
    } finally {
      this.dispatched.delete(`${flow.target.projectId}:${flow.target.id}`);
      this.entry(flow.target).serial++;
      flow.busy = false; flow.accepting = false; this.changed();
    }
  };

}

const AcceptContext = createContext<{ owner: AcceptInteractionOwner; revision: number } | null>(null);
export function AcceptInteractionProvider({ children, ...inputs }: Inputs & { children: ReactNode }) {
  const inputRef = useRef(inputs);
  inputRef.current = inputs;
  const [revision, redraw] = useState(0);
  const [owner] = useState(() => new AcceptInteractionOwner(() => inputRef.current, () => redraw(value => value + 1)));
  useEffect(() => { owner.synchronize(); });
  useEffect(() => subscribeProjectionSignals(signal => owner.invalidate(signal)), [owner]);
  useEffect(() => subscribeReadAdmission(() => owner.retryDeferred()), [owner]);
  return <AcceptContext.Provider value={{ owner, revision }}>{children}{owner.flow && <><AcceptFlowLease projectId={owner.flow.target.projectId} changeId={owner.flow.target.id} /><AcceptBasisChangeDialog flow={owner.flow} owner={owner} t={inputs.t} execution={inputs.executionFor(owner.flow.target)} /></>}</AcceptContext.Provider>;
}
export function useAcceptInteraction() {
  const context = useContext(AcceptContext);
  if (!context) throw new Error("AcceptAction requires the ProjectEntry Accept owner");
  return context.owner;
}
