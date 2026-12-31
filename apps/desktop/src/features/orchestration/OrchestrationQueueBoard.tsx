import { Concept } from "../../components/ui/Concept";
import { Fragment, useEffect, useId, useRef, useState, type DragEvent, type MouseEvent, type ReactNode } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { DisclosureChevron } from "../../components/ui/Disclosure";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { CheckCircleIcon, CircleHintIcon, CircleIcon, FlowchartIcon, PlayIcon, WarningIcon } from "../../components/ui/icons";
import type { Locale } from "../../i18n/locales";
import {
  advanceQueueObject,
  control,
  adoptionBlockReason,
  isCurrentTask,
  moveQueueObject,
  type Projection,
  type QueueAnchor,
  type QueueObject,
  type QueueReceipt,
  type QueueZone,
  type Task,
} from "./store";
import {
  advancingObjects,
  adoptionEligible,
  anchorForIndex,
  changeStatus,
  memberStatus,
  memberTitle,
  queueDropAllowed,
  queueKey,
  queueMoveTargets,
  queueZones,
  zoneObjects,
  type ObjectStatus,
} from "./queueBoardModel";
import { orchestrationCopy } from "./orchestrationCopy";

type Props = {
  projectId: string;
  value: Projection | null;
  queue: QueueObject[];
  revision: number;
  loading: boolean;
  error: unknown;
  onRetry: () => void | Promise<void>;
  onReceipt: (receipt: QueueReceipt) => void;
  reload: () => Promise<void>;
  rebuilding: boolean;
  onRebuild: () => void | Promise<void>;
  locale: Locale;
  onOpenChange: (id: string) => void | Promise<void>;
};

type Mutation = { object: QueueObject; phase: "pending" | "failed"; error?: unknown };
type Notice = { kind: "readbackFailed" | "actualAttribution" | "unknownResult" | "anchorMissing" | "notAdmitted"; text: string };

function same(left: Pick<QueueObject, "kind" | "id">, right: Pick<QueueObject, "kind" | "id">) {
  return left.kind === right.kind && left.id === right.id;
}

function StatusIcon({ status, copy }: { status: ObjectStatus; copy: (typeof orchestrationCopy)[Locale] }) {
  const descriptionId = useId();
  const Icon = status.tone === "work" ? PlayIcon
    : status.tone === "ready" ? CheckCircleIcon
      : status.tone === "blocked" ? WarningIcon
        : status.tone === "pending" ? CircleHintIcon : CircleIcon;
  return <>
    <span className="orchestration-queue__status-icon" role="img" tabIndex={0} data-tone={status.tone}
      aria-label={`${copy.statusName}：${status.label}`} aria-describedby={descriptionId}>
      <Icon aria-hidden="true" size={14} />
    </span>
    <span id={descriptionId} className="sr-only">{status.detail}</span>
  </>;
}

function ZoneHeading({ zone, count, temporary, copy }: {
  zone: QueueZone; count: ReactNode; temporary?: ReactNode; copy: (typeof orchestrationCopy)[Locale];
}) {
  return <h4 className="orchestration-queue__zone-title">
    <span>{copy.zoneLabel(zone)}</span>
    <span className="orchestration-queue__zone-count">{count}{temporary}</span>
  </h4>;
}

export function OrchestrationQueueBoard({ projectId, value, queue, revision, loading, error, onRetry, onReceipt, reload, rebuilding, onRebuild, locale, onOpenChange }: Props) {
  const copy = orchestrationCopy[locale];
  const [dragging, setDragging] = useState<QueueObject | null>(null);
  const draggingRef = useRef<QueueObject | null>(null);
  const [dropIndex, setDropIndex] = useState<number | null>(null);
  const dropIndexRef = useRef<number | null>(null);
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [mutations, setMutations] = useState<ReadonlyMap<string, Mutation>>(() => new Map());
  const [failures, setFailures] = useState<ReadonlyMap<string, { error: unknown; label: string }>>(() => new Map());
  const [notices, setNotices] = useState<ReadonlyMap<string, Notice>>(() => new Map());
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(() => new Set());

  useEffect(() => {
    if (loading || error != null) return;
    const failedKeys = [...mutations].filter(([, mutation]) => mutation.phase === "failed").map(([key]) => key);
    if (failedKeys.length > 0) setMutations(current => {
      const next = new Map(current);
      for (const key of failedKeys) next.delete(key);
      return next;
    });
    setNotices(current => {
      let next: Map<string, Notice> | null = null;
      for (const [key, notice] of current) {
        if (notice.kind === "readbackFailed") {
          next ??= new Map(current);
          next.set(key, { kind: "actualAttribution", text: copy.actualAttribution });
        }
      }
      return next ?? current;
    });
  }, [revision, loading, error, copy.actualAttribution]);

  const configuration = value?.snapshot.configuration;
  const currentTasks = value?.snapshot.tasks.filter(isCurrentTask) ?? [];
  const workCount = currentTasks.filter(task => task.group === "work" && !task.temporary).length;
  const blockedCount = currentTasks.filter(task => task.group === "blocked").length;
  const humanStarts = value?.snapshot.humanStartCount ?? 0;
  const overCapacity = configuration != null && workCount + humanStarts > configuration.workLimit;
  const waiting = zoneObjects(queue, "waiting");
  const visibleWaiting = waiting.filter(object => !mutations.has(queueKey(object)));
  const pending = busyKey != null;
  const workObjects = zoneObjects(queue, "work");
  const advancing = advancingObjects(queue);
  const syntheticMutations = [...mutations.values()].filter(mutation => !workObjects.some(object => same(object, mutation.object)));

  function updateMutations(change: (next: Map<string, Mutation>) => void) {
    setMutations(current => { const next = new Map(current); change(next); return next; });
  }

  function updateFailures(change: (next: Map<string, { error: unknown; label: string }>) => void) {
    setFailures(current => { const next = new Map(current); change(next); return next; });
  }

  function updateNotices(change: (next: Map<string, Notice>) => void) {
    setNotices(current => { const next = new Map(current); change(next); return next; });
  }

  function dropDiagnostic(key: string) {
    updateFailures(next => next.delete(key));
    updateNotices(next => next.delete(key));
  }

  function resolveMutations() {
    updateMutations(next => { for (const [key, mutation] of next) if (mutation.phase === "failed") next.delete(key); });
  }

  function begin(event: DragEvent<HTMLElement>, object: QueueObject) {
    if (object.advancing || pending) { event.preventDefault(); return; }
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("application/x-sdable-queue", queueKey(object));
    draggingRef.current = object;
    setDragging(object);
    setDropIndex(null);
    dropIndexRef.current = null;
  }

  function end() {
    draggingRef.current = null;
    setDragging(null);
    setDropIndex(null);
    dropIndexRef.current = null;
  }

  function toggle(key: string) {
    setExpanded(current => {
      const next = new Set(current);
      if (next.has(key)) next.delete(key); else next.add(key);
      return next;
    });
  }

  async function run(object: QueueObject, target: QueueZone, anchor: QueueAnchor | null) {
    if (pending || !queueDropAllowed(object, target)) return;
    const key = queueKey(object);
    setBusyKey(key);
    dropDiagnostic(key);
    if (target === "work") updateMutations(next => next.set(key, { object, phase: "pending" }));
    try {
      const receipt = target === "work"
        ? await advanceQueueObject(projectId, object.kind, object.id, crypto.randomUUID())
        : await moveQueueObject(projectId, object.kind, object.id, target, target === "waiting" ? anchor : null, crypto.randomUUID());
      onReceipt(receipt);
      resolveMutations();
      updateMutations(next => next.delete(key));
      setNotices(new Map());
      if (target !== "work" && receipt.anchorMissing) updateNotices(next => next.set(key, { kind: "anchorMissing", text: copy.anchorMissing }));
      else if (!receipt.admitted) updateNotices(next => next.set(key, { kind: "notAdmitted", text: copy.notAdmitted }));
    } catch (error) {
      updateFailures(next => next.set(key, { error, label: target === "work" ? copy.advancingFailed : copy.moveFailed }));
      if (target === "work") updateMutations(next => next.set(key, { object, phase: "failed", error }));
      let readback = true;
      try { await reload(); } catch { readback = false; }
      if (readback) {
        resolveMutations();
        setNotices(new Map([[key, target === "work" ? { kind: "unknownResult", text: copy.unknownResult } : { kind: "actualAttribution", text: copy.actualAttribution }]]));
      } else {
        updateNotices(next => next.set(key, { kind: "readbackFailed", text: copy.readbackFailed }));
      }
    } finally {
      setBusyKey(null);
    }
  }

  async function adopt(object: QueueObject) {
    const stage = object.members.find(member => member.changeId === object.id)?.stage
      ?? value?.titles?.[object.id]?.stage ?? null;
    if (pending || object.kind !== "change" || !adoptionEligible(stage)) return;
    if (adoptionBlockReason({ changeId: object.id, stage }, value) != null) return;
    const key = queueKey(object);
    setBusyKey(key);
    dropDiagnostic(key);
    try {
      if (!(await control(projectId, "adopt", { changeId: object.id }))) {
        throw new Error(copy.failed);
      }
      await reload();
    } catch (error) {
      updateFailures(next => next.set(key, { error, label: copy.failed }));
      await reload().catch(() => {});
    } finally {
      setBusyKey(null);
    }
  }

  function updateDropIndex(event: DragEvent<HTMLElement>) {
    const rows = [...event.currentTarget.querySelectorAll<HTMLElement>("[data-waiting-row]")];
    let index = rows.length;
    for (let position = 0; position < rows.length; position++) {
      const rect = rows[position]!.getBoundingClientRect();
      if (event.clientY < rect.top + rect.height / 2) { index = position; break; }
    }
    dropIndexRef.current = index;
    setDropIndex(index);
  }

  function zoneOver(event: DragEvent<HTMLElement>, target: QueueZone) {
    const object = draggingRef.current;
    if (!object || !queueDropAllowed(object, target)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = "move";
    if (target === "waiting") updateDropIndex(event);
  }

  function zoneDrop(event: DragEvent<HTMLElement>, target: QueueZone) {
    event.preventDefault();
    event.stopPropagation();
    const object = draggingRef.current;
    const index = dropIndexRef.current;
    end();
    if (!object || !queueDropAllowed(object, target)) return;
    if (target === "waiting") {
      void run(object, target, anchorForIndex(visibleWaiting, index ?? visibleWaiting.length, object));
      return;
    }
    void run(object, target, null);
  }

  function moveWithinWaiting(object: QueueObject, direction: -1 | 1) {
    const index = visibleWaiting.findIndex(entry => same(entry, object));
    if (index < 0) return;
    if (direction < 0) {
      const previous = visibleWaiting[index - 1];
      if (previous) void run(object, "waiting", { kind: previous.kind, id: previous.id });
      return;
    }
    const anchor = visibleWaiting[index + 2];
    void run(object, "waiting", anchor ? { kind: anchor.kind, id: anchor.id } : null);
  }

  function insertFirst(object: QueueObject) {
    const first = visibleWaiting[0];
    void run(object, "waiting", first ? { kind: first.kind, id: first.id } : null);
  }

  function rowClick(event: MouseEvent<HTMLLIElement>, object: QueueObject) {
    if (object.kind !== "initiative") return;
    if ((event.target as HTMLElement).closest("button")) return;
    toggle(queueKey(object));
  }

  function row(object: QueueObject, status: ObjectStatus | null) {
    const key = queueKey(object);
    const isInitiative = object.kind === "initiative";
    const expandedNow = expanded.has(key);
    const membersId = `${key}-members`;
    const title = object.title ?? object.id;
    const busy = busyKey === key || object.advancing;
    const movable = queueMoveTargets(object.zone);
    const index = visibleWaiting.findIndex(entry => same(entry, object));
    const last = visibleWaiting.length - 1;
    const stage = object.members.find(member => member.changeId === object.id)?.stage
      ?? value?.titles?.[object.id]?.stage ?? null;
    const adoptable = !isInitiative && object.zone === "outside" && adoptionEligible(stage);
    const adoptReason = adoptable
      ? adoptionBlockReason({ changeId: object.id, stage }, value) : "notEligible";
    const displayStatus = isInitiative ? null : status;
    return <li key={key} className="orchestration-queue__item" data-zone={object.zone}
      data-waiting-row={object.zone === "waiting" || undefined}
      data-advancing={object.advancing || undefined}
      data-manually-removed={object.manuallyRemoved || undefined}
      draggable={!busy}
      onClick={event => rowClick(event, object)}
      onDragStart={event => begin(event, object)}
      onDragEnd={end}>
      <span className="orchestration-queue__position" aria-hidden="true">
        {object.zone === "waiting" && !object.advancing && object.waitingPosition != null ? copy.queuePosition(object.waitingPosition) : ""}
      </span>
      <span className="orchestration-queue__handle" aria-hidden="true" data-hidden={object.advancing || busyKey === key || undefined} title={copy.dragHandle(title)}>⠿</span>
      {displayStatus
        ? <StatusIcon status={displayStatus} copy={copy} />
        : <span className="orchestration-queue__type-icon" aria-hidden="true"><FlowchartIcon size={14} /></span>}
      <div className="orchestration-queue__identity">
        <div className="orchestration-queue__title-line">
          {isInitiative
            ? <button type="button" className="orchestration-queue__title" aria-expanded={expandedNow} aria-controls={membersId}
              onClick={event => { event.stopPropagation(); toggle(key); }}>{title}<DisclosureChevron /></button>
            : <button type="button" className="orchestration-queue__title" onClick={event => { event.stopPropagation(); void onOpenChange(object.id); }}><Concept kind="change" display="icon" size={14} /> {title}</button>}
          {isInitiative && <span className="orchestration-queue__member-count" role="img" aria-label={copy.membersLabel(object.members.length)}>{copy.memberCount(object.members.length)}</span>}
        </div>
        <span className="orchestration-queue__status">
          {isInitiative ? copy.membersLabel(object.members.length) : <>{displayStatus?.label}{displayStatus?.manual && ` · ${displayStatus.manual}`}</>}
        </span>
      </div>
      <div className="orchestration-queue__actions">
        {adoptable && <ActionButton purpose="manage" type="button" busy={busyKey === key} disabled={pending || busy || adoptReason != null}
          title={adoptReason != null ? copy[adoptReason] : copy.adopt} onClick={event => { event.stopPropagation(); void adopt(object); }}>{copy.adopt}</ActionButton>}
        {movable.includes("waiting") && object.zone === "outside" &&
          <ActionButton purpose="manage" type="button" busy={busyKey === key} disabled={pending || busy}
            onClick={event => { event.stopPropagation(); insertFirst(object); }}>{copy.waitingFirst}</ActionButton>}
        {movable.includes("work") &&
          <ActionButton purpose="advance" type="button" busy={busyKey === key} disabled={pending || busy}
            onClick={event => { event.stopPropagation(); void run(object, "work", null); }}>{copy.advanceNow}</ActionButton>}
        {object.zone === "waiting" && <>
          <ActionButton purpose="manage" type="button" busy={busyKey === key} disabled={pending || busy || index <= 0}
            onClick={event => { event.stopPropagation(); moveWithinWaiting(object, -1); }}>{copy.moveUp}</ActionButton>
          <ActionButton purpose="manage" type="button" busy={busyKey === key} disabled={pending || busy || index < 0 || index >= last}
            onClick={event => { event.stopPropagation(); moveWithinWaiting(object, 1); }}>{copy.moveDown}</ActionButton>
        </>}
        {movable.includes("outside") &&
          <ActionButton purpose="manage" type="button" busy={busyKey === key} disabled={pending || busy}
            onClick={event => { event.stopPropagation(); void run(object, "outside", null); }}>{copy.moveOutside}</ActionButton>}
        {!isInitiative && (object.zone === "work" || object.zone === "blocked") && <TakeOverButton task={currentTasks.find(task => task.changeId === object.id)} pending={pending}
          onHandover={() => void control(projectId, "handover", { changeId: object.id })} copy={copy} />}
      </div>
      {isInitiative && expandedNow && <ul id={membersId} className="orchestration-queue__members">
        {object.members.map(member => <li key={member.changeId} className="orchestration-queue__member" data-stage={member.stage}>
          <span className="orchestration-queue__member-title"><Concept kind="change" display="icon" size={14} /> {memberTitle(value, member)}</span>
          <span className="orchestration-queue__member-status">{memberStatus(value, member, copy)}</span>
        </li>)}
      </ul>}
    </li>;
  }

  function syntheticRow(mutation: Mutation) {
    const key = queueKey(mutation.object);
    const title = mutation.object.title ?? mutation.object.id;
    return <li key={`synthetic:${key}`} className="orchestration-queue__item" data-zone="work" data-synthetic aria-busy={mutation.phase === "pending" || undefined}>
      <span className="orchestration-queue__position" aria-hidden="true" />
      <span className="orchestration-queue__handle" aria-hidden="true" data-hidden="true">⠿</span>
      <span className="orchestration-queue__status-icon" role="img" tabIndex={0} data-tone={mutation.phase === "failed" ? "blocked" : "pending"}
        aria-label={`${copy.statusName}：${mutation.phase === "failed" ? copy.advancingFailed : copy.pendingAdvance}`}>
        {mutation.phase === "failed" ? <WarningIcon aria-hidden="true" size={14} /> : <CircleHintIcon aria-hidden="true" size={14} />}
      </span>
      <div className="orchestration-queue__identity">
        <div className="orchestration-queue__title-line"><span className="orchestration-queue__title orchestration-queue__title--static">{title}</span></div>
        <span className="orchestration-queue__status">{mutation.phase === "failed" ? copy.advancingFailed : copy.pendingAdvance}</span>
      </div>
    </li>;
  }

  const zone = (target: QueueZone) => {
    const objects = target === "work" ? workObjects
      : target === "waiting" ? visibleWaiting
        : zoneObjects(queue, target).filter(object => !mutations.has(queueKey(object)));
    const dropped = dragging != null && queueDropAllowed(dragging, target);
    const placeholder = target === "waiting" && dropped;
    return <section key={target} className="orchestration-queue__zone" data-queue-zone={target}
      data-drop={dropped ? "allowed" : undefined}
      aria-label={copy.zoneLabel(target)}
      onDragOver={event => zoneOver(event, target)}
      onDragLeave={event => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDropIndex(null); }}
      onDrop={event => zoneDrop(event, target)}>
      <ZoneHeading zone={target} copy={copy}
        count={target === "work"
          ? <>{workCount}/{configuration?.workLimit ?? "—"}</>
          : target === "blocked" ? <>{blockedCount}/{configuration?.blockedLimit ?? "—"}</> : objects.length}
        temporary={target === "work" && humanStarts > 0
          ? <span className="orchestration-queue__temporary" title={copy.temporaryHelp(humanStarts)} aria-label={copy.temporaryHelp(humanStarts)}>{copy.temporary(humanStarts)}</span>
          : undefined} />
      {objects.length === 0 && !placeholder && !(target === "work" && syntheticMutations.length > 0)
        ? <p className="orchestration-tasks__empty">{copy.zoneEmpty(target)}</p>
        : <ul className="orchestration-queue__list">
          {target === "work" && syntheticMutations.map(syntheticRow)}
          {target === "waiting" ? objects.map((object, index) => <Fragment key={queueKey(object)}>
            {placeholder && dropIndex === index && <li className="orchestration-queue__placeholder" aria-hidden="true">{copy.dropHere}</li>}
            {row(object, changeStatus(value, object, copy, overCapacity))}
          </Fragment>) : objects.map(object => row(object, changeStatus(value, object, copy, overCapacity)))}
          {placeholder && (dropIndex ?? -1) >= objects.length && <li className="orchestration-queue__placeholder" aria-hidden="true">{copy.dropHere}</li>}
        </ul>}
    </section>;
  };

  if (loading && queue.length === 0) return <p className="orchestration-tasks__empty" role="status">{copy.readingQueue}</p>;
  if (error && queue.length === 0) return <div className="orchestration-adoption__error" role="status">
    <ErrorProjection compact title={copy.queueFailed} error={error} locale={locale} fallback={copy.queueFailed} summary={copy.queueFailed} />
    <ActionButton purpose="assist" type="button" onClick={() => void onRetry()}>{copy.retryRead}</ActionButton>
  </div>;

  return <div className="orchestration-queue" data-dragging={dragging ? "true" : undefined}>
    <div className="orchestration-queue__toolbar">
      <ActionButton purpose="manage" type="button" busy={rebuilding} disabled={loading || pending}
        onClick={() => void onRebuild()}>{copy.rebuildQueue}</ActionButton>
      {dragging && <span className="orchestration-queue__dragging" role="status">{copy.dragging(dragging.title ?? dragging.id)}</span>}
      {advancing.length > 0 && <span className="orchestration-queue__advancing" role="status">{copy.pendingAdvance}</span>}
    </div>
    {error != null && queue.length > 0 && <div className="orchestration-adoption__error" role="status">
      <ErrorProjection compact title={copy.queueFailed} error={error} locale={locale} fallback={copy.queueFailed} summary={copy.queueFailed} />
      <ActionButton purpose="assist" type="button" onClick={() => void onRetry()}>{copy.retryRead}</ActionButton>
    </div>}
    {[...notices].map(([key, notice]) => <p key={`notice:${key}`} className="orchestration-queue__notice" role="status">{notice.text}</p>)}
    {[...failures].map(([key, failure]) => <ErrorProjection key={`failure:${key}`} compact error={failure.error} locale={locale} fallback={failure.label} summary={failure.label} />)}
    <div className="orchestration-queue__board">
      {queueZones.map(zone)}
    </div>
  </div>;
}

function TakeOverButton({ task, pending, onHandover, copy }: {
  task: Task | undefined;
  pending: boolean;
  onHandover: () => void;
  copy: (typeof orchestrationCopy)[Locale];
}) {
  if (!task) return null;
  return <ActionButton purpose="manage" type="button" disabled={pending}
    onClick={event => { event.stopPropagation(); onHandover(); }}>{copy.takeOver}</ActionButton>;
}
