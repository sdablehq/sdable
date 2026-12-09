import { useEffect, useId, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { SettingsRow } from "../settings/SettingsGroup";
import { DisclosureChevron } from "../../components/ui/Disclosure";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { useLocale } from "../../i18n";
import { orchestrationCopy } from "./orchestrationCopy";
import { invoke } from "../../lib/desktop";
import { DraftOpenSpecCheck } from "../projects/DraftOpenSpecCheck";
import { managedDraftOpenSpecCheck } from "../projects/startupChecks";
import { AcceptanceChecks } from "../projects/AcceptanceChecks";
import { AcceptanceObservations } from "../projects/AcceptanceObservations";
import { type Projection, type QueueObject, type Task, adoptionBlockReason, control, isCurrentTask, readOrchestrationQueue, rebuildOrchestrationQueue, refresh, removeFromOrchestrationQueue, useOrchestration } from "./store";

export type AdoptionListItem = { id: string; title: string; stage: "Running" | "Ready"; revision: number };
type Adoptable = { loading: boolean; error: unknown; items: AdoptionListItem[] };

const waitingReasons = ["humanDecision", "operationFailed", "acceptanceBlocked",
  "explicitContinuationRequired", "noProgress", "humanStopped", "humanPaused"] as const;

export function OrchestrationDialog({ projectId, onOpenChange, onClose }: {
  projectId: string;
  onOpenChange: (id: string) => void | Promise<void>;
  onClose: () => void;
}) {
  const { value, error, readError, busy } = useOrchestration(projectId);
  const configuration = value?.snapshot.configuration;
  const currentTasks = value?.snapshot.tasks.filter(isCurrentTask) ?? [];
  const workCount = currentTasks.filter(task => task.group === "work").length;
  const blockedCount = currentTasks.length - workCount;
  const [limits, setLimits] = useState<{ workLimit?: string; blockedLimit?: string }>({});
  const workInput = limits.workLimit ?? String(configuration?.workLimit ?? "");
  const blockedInput = limits.blockedLimit ?? String(configuration?.blockedLimit ?? "");
  const changed = configuration != null && (
    workInput === "" || Number(workInput) !== configuration.workLimit ||
    blockedInput === "" || Number(blockedInput) !== configuration.blockedLimit
  );
  const [validation, setValidation] = useState<"invalid" | { work: number; blocked: number } | null>(null);
  const [navigationError, setNavigationError] = useState<unknown>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [queue, setQueue] = useState<{ loading: boolean; error: unknown; items: QueueObject[] }>({ loading: true, error: null, items: [] });
  const [queueRevision, setQueueRevision] = useState(0);
  const [showCandidates, setShowCandidates] = useState(false);
  const candidatesId = useId();
  const [adoptable, setAdoptable] = useState<Adoptable>({ loading: true, error: null, items: [] });
  const [adoptRevision, setAdoptRevision] = useState(0);
  const adoptTrigger = useRef<HTMLButtonElement>(null);
  const restoreAdoptionFocus = useRef<string | null>(null);
  const [adoptionFocus, setAdoptionFocus] = useState(0);
  const titleId = useId();
  const validationId = useId();
  const workId = useId();
  const blockedId = useId();
  const pending = busy.has("control");
  const managed = new Set(currentTasks.map(task => task.changeId));
  const adoptableItems = adoptable.items.filter(change => !managed.has(change.id));
  const waitingQueue = queue.items
    .filter(object => object.zone === "waiting")
    .sort((left, right) => (left.waitingPosition ?? 0) - (right.waitingPosition ?? 0));
  const rebuildingQueue = busy.has("queue-rebuild");
  const { locale } = useLocale();
  const copy = orchestrationCopy[locale];
  useEffect(() => {
    if (!showCandidates) return;
    let active = true;
    setAdoptable(current => ({ ...current, loading: true, error: null }));
    void invoke<AdoptionListItem[]>("list_orchestration_adoption_candidates", { projectId }, { reportFailure: false }).then(items => {
      if (active) setAdoptable({ loading: false, error: null, items });
    }).catch(error => {
      if (active) setAdoptable({ loading: false, error, items: [] });
    });
    return () => { active = false; };
  }, [projectId, adoptRevision, showCandidates]);
  async function adopt(change: AdoptionListItem) {
    if (await control(projectId, "adopt", { changeId: change.id })) {
      adoptTrigger.current?.focus({ preventScroll: true });
      setAdoptable(current => ({ ...current, items: current.items.filter(item => item.id !== change.id) }));
    } else {
      restoreAdoptionFocus.current = change.id;
      setAdoptionFocus(value => value + 1);
    }
  }
  useEffect(() => {
    const id = restoreAdoptionFocus.current;
    if (id == null || busy.has(`adopt:${id}`)) return;
    restoreAdoptionFocus.current = null;
    document.querySelector<HTMLButtonElement>(`[data-adoption-change="${CSS.escape(id)}"]`)?.focus({ preventScroll: true });
  }, [busy, adoptionFocus]);
  async function reload() {
    setRefreshing(true);
    try { await refresh(projectId); } finally { setRefreshing(false); }
  }
  useEffect(() => {
    let active = true;
    setQueue(current => ({ ...current, loading: true, error: null }));
    void readOrchestrationQueue(projectId).then(items => {
      if (active) setQueue({ loading: false, error: null, items });
    }).catch(error => {
      if (active) setQueue({ loading: false, error, items: [] });
    });
    return () => { active = false; };
  }, [projectId, queueRevision]);
  async function removeQueueObject(object: QueueObject) {
    await removeFromOrchestrationQueue(projectId, object.kind, object.id);
    setQueueRevision(revision => revision + 1);
  }
  async function rebuildQueue() {
    await rebuildOrchestrationQueue(projectId);
    setQueueRevision(revision => revision + 1);
  }
  async function openChange(id: string) {
    setNavigationError(null);
    try { await onOpenChange(id); } catch (error) { setNavigationError(error); }
  }
  function editLimit(field: "workLimit" | "blockedLimit", input: HTMLInputElement) {
    const { value, valueAsNumber } = input;
    setLimits(current => {
      const next = { ...current };
      if (valueAsNumber === configuration?.[field]) delete next[field];
      else next[field] = value;
      return next;
    });
    setValidation(null);
  }
  async function save() {
    if (!changed || pending) return;
    const work = Number(workInput), blocked = Number(blockedInput);
    if (!workInput || !blockedInput || !Number.isSafeInteger(work) || work < 1 || !Number.isSafeInteger(blocked) || blocked < 0) {
      setValidation("invalid"); return;
    }
    if (work < workCount || blocked < blockedCount) {
      setValidation({ work: workCount, blocked: blockedCount }); return;
    }
    setValidation(null);
    if (await control(projectId, "configure", { workLimit: work, blockedLimit: blocked })) setLimits({});
  }
  return <Dialog onClose={onClose} labelledBy={titleId} className="orchestration-dialog-layer">
    <section className="confirmation-card orchestration-dialog">
      <header className="orchestration-dialog__header"><h2 id={titleId}>{copy.title}</h2><DialogCloseButton label={copy.close} onClick={onClose} /></header>
      <form className="orchestration-capacity" noValidate onSubmit={event => { event.preventDefault(); void save(); }}>
        <header className="orchestration-capacity__heading">
          <h3>{copy.capacity}</h3>
          {changed && <EditDecisionGroup className="edit-decision-group--inline" confirmType="submit" busy={pending}
            cancelLabel={copy.discard} confirmLabel={copy.save} onCancel={() => { setLimits({}); setValidation(null); }} />}
        </header>
        <SettingsRow label={<label htmlFor={workId}>{copy.workLimit}</label>}>
          <input id={workId} type="number" min="1" step="1" required disabled={!configuration || pending}
            aria-invalid={validation != null} aria-describedby={validation ? validationId : undefined}
            value={workInput} onChange={event => editLimit("workLimit", event.target)} />
        </SettingsRow>
        <SettingsRow label={<label htmlFor={blockedId}>{copy.blockLimit}</label>}>
          <input id={blockedId} type="number" min="0" step="1" required disabled={!configuration || pending}
            aria-invalid={validation != null} aria-describedby={validation ? validationId : undefined}
            value={blockedInput} onChange={event => editLimit("blockedLimit", event.target)} />
        </SettingsRow>
        {validation && <p id={validationId} role="alert">{validation === "invalid" ? copy.invalid : copy.minimumCapacity(validation.work, validation.blocked)}</p>}
      </form>
      <section className="orchestration-queue" aria-label={copy.queueLabel}>
        <header className="orchestration-tasks__heading"><h3>{copy.queue}</h3>
          <ActionButton purpose="manage" type="button" busy={rebuildingQueue} disabled={queue.loading}
            onClick={() => void rebuildQueue()}>{copy.rebuildQueue}</ActionButton>
        </header>
        {queue.loading && waitingQueue.length === 0 ? <p className="orchestration-tasks__empty" role="status">{copy.readingQueue}</p>
          : queue.error ? <div className="orchestration-adoption__error" role="status"><ErrorProjection compact title={copy.queueFailed} error={queue.error} locale={locale} fallback={copy.queueFailed} summary={copy.queueFailed} /><ActionButton purpose="assist" type="button" disabled={queue.loading} onClick={() => setQueueRevision(revision => revision + 1)}>{copy.retryRead}</ActionButton></div>
          : waitingQueue.length === 0 ? <p className="orchestration-tasks__empty">{copy.noQueue}</p>
          : <ul className="orchestration-adoption__list">{waitingQueue.map(object => {
            const key = `queue-remove:${object.id}`;
            return <li key={`${object.kind}:${object.id}`} className="orchestration-adoption__item">
              <div className="orchestration-adoption__identity">
                <strong title={object.title ?? object.id}>{object.title ?? object.id}</strong>
                <span className="orchestration-adoption__status">{copy.queuePosition(object.waitingPosition ?? 0)} · {object.kind === "initiative" ? copy.kindInitiative : copy.kindChange}</span>
              </div>
              <ActionButton purpose="manage" type="button" busy={busy.has(key)} disabled={busy.has(key)}
                onClick={() => void removeQueueObject(object)}>{copy.removeFromQueue}</ActionButton>
            </li>;
          })}</ul>}
      </section>
      <section className="orchestration-tasks" aria-label={copy.tasksLabel}>
        <header className="orchestration-tasks__heading"><h3>{copy.tasks}</h3>
          <ActionButton ref={adoptTrigger} type="button" purpose="manage" aria-expanded={showCandidates} aria-controls={candidatesId}
            onClick={() => {
              if (!showCandidates) setAdoptable({ loading: true, items: [], error: null });
              setShowCandidates(!showCandidates);
            }}>{copy.adopt}<DisclosureChevron /></ActionButton>
        </header>
        <div id={candidatesId} hidden={!showCandidates}>
          {showCandidates && <section className="orchestration-adoption" aria-label={copy.adopt}>
            {adoptable.loading && adoptableItems.length === 0 ? <p className="orchestration-tasks__empty" role="status">{copy.readingAdoptable}</p>
              : adoptable.error ? <div className="orchestration-adoption__error" role="status"><ErrorProjection compact title={copy.adoptableFailed} error={adoptable.error} locale={locale} fallback={copy.adoptableFailed} summary={copy.adoptableFailed} /><ActionButton purpose="assist" type="button" disabled={adoptable.loading} onClick={() => setAdoptRevision(revision => revision + 1)}>{copy.retryRead}</ActionButton></div>
              : adoptableItems.length === 0 ? <p className="orchestration-tasks__empty">{copy.noAdoptable}</p>
              : <ul className="orchestration-adoption__list">{adoptableItems.map(change => {
                const candidate = { projectId, changeId: change.id, revision: change.revision, stage: change.stage };
                const reason = adoptionBlockReason(candidate, value);
                const key = `adopt:${change.id}`;
                const adopting = busy.has(key);
                return <li key={change.id} className="orchestration-adoption__item">
                  <div className="orchestration-adoption__identity"><strong title={change.title}>{change.title}</strong>{reason && <span className="orchestration-adoption__status">{copy[reason]}</span>}</div>
                  <ActionButton purpose="advance" type="button" data-adoption-change={change.id} busy={adopting} disabled={reason != null} onClick={() => void adopt(change)}>{copy.adopt}</ActionButton>
                </li>;
              })}</ul>}
          </section>}
        </div>
        {value == null ? !readError && <p className="orchestration-tasks__empty" role="status">{copy.readingTasks}</p>
          : currentTasks.length === 0 ? <p className="orchestration-tasks__empty">{copy.noTasks}</p>
          : <ul className="orchestration-tasks__list">{currentTasks.map(task => <ManagedTaskRow key={task.id}
              task={task} title={value.titles?.[task.changeId]} requests={value.snapshot.requests}
              overCapacity={workCount + value.snapshot.humanStartCount > value.snapshot.configuration.workLimit}
              pending={pending} refreshing={refreshing} onRetryTitle={reload} onOpen={() => void openChange(task.changeId)}
              onHandover={() => void control(projectId, "handover", { changeId: task.changeId })} />)}</ul>}
        {readError != null && <div className="orchestration-read-error">
          <ErrorProjection compact error={readError} locale={locale} fallback={copy.readFailed} />
          <ActionButton purpose="assist" type="button" busy={refreshing} onClick={() => void reload()}>{copy.retryRead}</ActionButton>
        </div>}
      </section>
      <ErrorProjection compact error={navigationError} locale={locale} fallback={copy.openFailed} summary={copy.openFailed} />
      <ErrorProjection compact error={error ?? value?.failure} locale={locale} fallback={copy.readFailed} />
    </section>
  </Dialog>;
}

function ManagedTaskRow({ task, title, requests, overCapacity, pending, refreshing, onRetryTitle, onOpen, onHandover }: {
  task: Task;
  title: NonNullable<Projection["titles"]>[string] | undefined;
  requests: Projection["snapshot"]["requests"];
  overCapacity: boolean;
  pending: boolean;
  refreshing: boolean;
  onRetryTitle: () => Promise<void>;
  onOpen: () => void;
  onHandover: () => void;
}) {
  const { locale, t } = useLocale();
  const copy = orchestrationCopy[locale];
  const [expanded, setExpanded] = useState(false);
  const detailsId = useId();
  const failure = requests.find(request => request.id === task.lastOperation && request.state === "failed");
  const hasDetails = Boolean(failure || task.acceptanceWait);
  const openSpec = expanded && failure ? managedDraftOpenSpecCheck(failure.result) : null;
  const reason = waitingReasons.find(reason => reason === task.waitingReason);
  const operation = task.operation ? requests.find(request => request.id === task.operation) : null;
  const kind = operation?.kind;
  const pendingLabel = operation?.state !== "unknown" && (kind === "start" || kind === "prepareAccept" || kind === "accept")
    ? copy[kind] : copy.operationPending;
  const status = task.waitingReason ? copy[reason ?? "unknownReason"]
    : task.operation ? pendingLabel : title?.stage ?? copy.unknownStatus;
  const manual = task.humanStart && (title?.humanStartPaused ? copy.manualPaused : overCapacity ? copy.manualTemp : null);

  return <li className="orchestration-task">
    <div className="orchestration-task-columns">
      <div className="orchestration-task__identity">{title?.title
        ? <ActionButton purpose="entry" type="button" className="orchestration-task__title" onClick={onOpen}>{title.title}</ActionButton>
        : <span>{copy.titleFailed}</span>}</div>
      <span className="orchestration-task__status">{status}{manual && ` · ${manual}`}</span>
      <div className="orchestration-task__actions">
        {!title?.title && <>
          <ActionButton purpose="assist" type="button" disabled={refreshing} onClick={() => void onRetryTitle()}>{copy.retryTitle}</ActionButton>
          <ActionButton purpose="entry" type="button" onClick={onOpen}>{copy.openTask}</ActionButton>
        </>}
        {hasDetails && <ActionButton purpose="assist" type="button" aria-expanded={expanded} aria-controls={detailsId}
          onClick={() => setExpanded(!expanded)}>{t.detail}<DisclosureChevron /></ActionButton>}
        {title?.canRetryAcceptance && <ActionButton purpose="advance" type="button" onClick={onOpen}>{copy.resolveAcceptance}</ActionButton>}
        <ActionButton purpose="manage" type="button" disabled={pending} onClick={onHandover}>{copy.takeOver}</ActionButton>
      </div>
    </div>
    <ErrorProjection compact error={title?.error} locale={locale} fallback={copy.readTitleFailed} summary={copy.readTitleFailed} />
    {hasDetails && <div id={detailsId} hidden={!expanded}>
      {expanded && failure && <section className="orchestration-task__observation"><h4>{copy.historical}</h4>
        {openSpec ? <DraftOpenSpecCheck check={openSpec} t={t} />
          : <ErrorProjection compact announce={false} error={failure.result} locale={locale} fallback={copy.historicalFailed} />}
      </section>}
      {expanded && task.acceptanceWait && <section className="orchestration-task__observation"><h4>{copy.acceptanceObservation}</h4>
        <AcceptanceChecks checks={task.acceptanceWait.checks} t={t} density="compact" expandable />
        <AcceptanceObservations facts={task.acceptanceWait} t={t} />
      </section>}
    </div>}
  </li>;
}
