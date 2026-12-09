import { useRef, useState, type DragEvent } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Locale } from "../../i18n/locales";
import { orchestrationCopy } from "./orchestrationCopy";
import {
  advanceQueueObject,
  moveQueueObject,
  type QueueAnchor,
  type QueueObject,
  type QueueReceipt,
  type QueueZone,
} from "./store";

const zones: QueueZone[] = ["work", "blocked", "waiting", "outside"];

export function queueMoveTargets(zone: QueueZone): QueueZone[] {
  switch (zone) {
    case "outside": return ["waiting", "work"];
    case "waiting": return ["waiting", "work", "outside"];
    case "work":
    case "blocked": return ["outside"];
  }
}

export function queueDropAllowed(object: Pick<QueueObject, "zone" | "advancing">, target: QueueZone) {
  return !object.advancing && queueMoveTargets(object.zone).includes(target);
}

type Props = {
  projectId: string;
  queue: QueueObject[];
  loading: boolean;
  error: unknown;
  onRetry: () => void;
  onReceipt: (receipt: QueueReceipt) => void;
  rebuilding: boolean;
  onRebuild: () => void;
  locale: Locale;
};

export function OrchestrationQueueBoard({ projectId, queue, loading, error, onRetry, onReceipt, rebuilding, onRebuild, locale }: Props) {
  const copy = orchestrationCopy[locale];
  const [dragging, setDragging] = useState<QueueObject | null>(null);
  const draggingRef = useRef<QueueObject | null>(null);
  const [applying, setApplying] = useState<string | null>(null);
  const [failure, setFailure] = useState<unknown>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const objectsIn = (zone: QueueZone) => queue
    .filter(object => object.zone === zone)
    .sort((left, right) => (left.waitingPosition ?? 0) - (right.waitingPosition ?? 0));
  const waiting = objectsIn("waiting");
  const pending = applying != null;

  function begin(event: DragEvent<HTMLElement>, object: QueueObject) {
    if (object.advancing || pending) { event.preventDefault(); return; }
    event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("application/x-sdable-queue", `${object.kind}:${object.id}`);
    draggingRef.current = object;
    setDragging(object);
    setNotice(null);
  }

  function end() {
    draggingRef.current = null;
    setDragging(null);
  }

  async function run(object: QueueObject, request: () => Promise<QueueReceipt>) {
      setApplying(`${object.kind}:${object.id}`);
    setFailure(null);
    setNotice(null);
    try {
      const receipt = await request();
      onReceipt(receipt);
      if (receipt.anchorMissing) setNotice(copy.anchorMissing);
      else if (!receipt.admitted) setNotice(copy.notAdmitted);
    } catch (error) {
      setFailure(error);
    } finally {
      setApplying(null);
    }
  }

  function apply(object: QueueObject, target: QueueZone, anchor: QueueAnchor | null) {
    if (pending || !queueDropAllowed(object, target)) return;
    void run(object, () => moveQueueObject(projectId, object.kind, object.id, target, target === "waiting" ? anchor : null, crypto.randomUUID()));
  }

  function advance(object: QueueObject) {
    if (pending || object.advancing) return;
    void run(object, () => advanceQueueObject(projectId, object.kind, object.id, crypto.randomUUID()));
  }

  function dropOn(event: DragEvent<HTMLElement>, target: QueueZone, anchor: QueueAnchor | null) {
    event.preventDefault();
    event.stopPropagation();
    const object = draggingRef.current;
    end();
    if (object) apply(object, target, anchor);
  }

  function zoneDrop(event: DragEvent<HTMLElement>, target: QueueZone) {
    event.preventDefault();
    const object = draggingRef.current;
    end();
    if (object && queueDropAllowed(object, target)) apply(object, target, null);
  }

  function zoneOver(event: DragEvent<HTMLElement>, target: QueueZone) {
    const object = draggingRef.current;
    if (object && queueDropAllowed(object, target)) {
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
    }
  }

  function anchorFor(object: QueueObject, direction: -1 | 1): QueueAnchor | null {
    const index = waiting.findIndex(entry => entry.kind === object.kind && entry.id === object.id);
    const anchor = waiting[index + direction + (direction > 0 ? 1 : 0)];
    return anchor ? { kind: anchor.kind, id: anchor.id } : null;
  }

  const row = (object: QueueObject, anchor: QueueAnchor | null) => {
    const key = `${object.kind}:${object.id}`;
    const busy = applying === key;
    const index = waiting.findIndex(entry => entry.kind === object.kind && entry.id === object.id);
    const last = waiting.length - 1;
    const movable = queueMoveTargets(object.zone);
    const state = object.advancing ? copy.pendingAdvance : null;
    return <li
      key={key}
      className="orchestration-queue__item"
      draggable={!object.advancing && !pending}
      data-zone={object.zone}
      data-advancing={object.advancing || undefined}
      onDragStart={event => begin(event, object)}
      onDragEnd={end}
      onDragOver={event => zoneOver(event, object.zone)}
      onDrop={anchor != null || object.zone === "waiting" ? event => dropOn(event, object.zone, anchor) : undefined}
    >
      <div className="orchestration-queue__identity">
        <strong title={object.title ?? object.id}>{object.title ?? object.id}</strong>
        <span className="orchestration-queue__status">
          {object.zone === "waiting" && `${copy.queuePosition(object.waitingPosition ?? 0)} · `}
          {object.kind === "initiative" ? copy.kindInitiative : copy.kindChange}
          {state && ` · ${state}`}
        </span>
      </div>
      <div className="orchestration-queue__actions">
        {object.zone === "waiting" && <>
          <ActionButton purpose="manage" type="button" busy={busy} disabled={pending || object.advancing || index <= 0}
            onClick={() => apply(object, "waiting", { kind: waiting[index - 1]!.kind, id: waiting[index - 1]!.id })}>{copy.moveUp}</ActionButton>
          <ActionButton purpose="manage" type="button" busy={busy} disabled={pending || object.advancing || index >= last}
            onClick={() => apply(object, "waiting", anchorFor(object, 1))}>{copy.moveDown}</ActionButton>
        </>}
        {movable.includes("waiting") && <ActionButton purpose="manage" type="button" busy={busy} disabled={pending || object.advancing || object.zone === "waiting"}
          onClick={() => apply(object, "waiting", null)}>{copy.moveToWaiting}</ActionButton>}
        {movable.includes("work") && <ActionButton purpose="advance" type="button" busy={busy} disabled={pending || object.advancing}
          onClick={() => advance(object)}>{copy.advanceNow}</ActionButton>}
        {movable.includes("outside") && <ActionButton purpose="manage" type="button" busy={busy} disabled={pending || object.advancing}
          onClick={() => apply(object, "outside", null)}>{copy.moveOutside}</ActionButton>}
      </div>
    </li>;
  };

  if (loading && queue.length === 0) return <p className="orchestration-tasks__empty" role="status">{copy.readingQueue}</p>;
  if (error) return <div className="orchestration-adoption__error" role="status">
    <ErrorProjection compact title={copy.queueFailed} error={error} locale={locale} fallback={copy.queueFailed} summary={copy.queueFailed} />
    <ActionButton purpose="assist" type="button" onClick={onRetry}>{copy.retryRead}</ActionButton>
  </div>;

  return <div className="orchestration-queue">
    <div className="orchestration-queue__toolbar">
      <ActionButton purpose="manage" type="button" busy={rebuilding} disabled={loading || pending}
        onClick={onRebuild}>{copy.rebuildQueue}</ActionButton>
      {dragging && <span className="orchestration-queue__dragging" role="status">{copy.dragging(dragging.title ?? dragging.id)}</span>}
    </div>
    {notice && <p className="orchestration-queue__notice" role="status">{notice}</p>}
    {failure != null && <ErrorProjection compact error={failure} locale={locale} fallback={copy.moveFailed} summary={copy.moveFailed} />}
    {zones.map(zone => <section key={zone} className="orchestration-queue__zone" data-queue-zone={zone}
      aria-label={copy.zoneLabel(zone)}
      onDragOver={event => zoneOver(event, zone)}
      onDrop={event => zoneDrop(event, zone)}>
      <h4 className="orchestration-queue__zone-title">{copy.zoneLabel(zone)}<span className="orchestration-queue__count">{objectsIn(zone).length}</span></h4>
      {objectsIn(zone).length === 0
        ? <p className="orchestration-tasks__empty">{copy.zoneEmpty(zone)}</p>
        : <ul className="orchestration-queue__list">{objectsIn(zone).map(object => row(object, zone === "waiting" ? { kind: object.kind, id: object.id } : null))}</ul>}
      {zone === "waiting" && dragging && queueDropAllowed(dragging, "waiting") &&
        <div className="orchestration-queue__tail" onDragOver={event => zoneOver(event, "waiting")}
          onDrop={event => dropOn(event, "waiting", null)}>{copy.dropAtEnd}</div>}
    </section>)}
  </div>;
}
