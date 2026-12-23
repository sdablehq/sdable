import { useEffect, useId, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { useLocale } from "../../i18n";
import { orchestrationCopy } from "./orchestrationCopy";
import { control, isCurrentTask, readOrchestrationQueue, rebuildOrchestrationQueue, refresh, useOrchestration, type QueueObject, type QueueReceipt } from "./store";
import { OrchestrationQueueBoard } from "./OrchestrationQueueBoard";
import { listen } from "../../lib/events";

export function OrchestrationDialog({ projectId, onOpenChange, onClose }: {
  projectId: string;
  onOpenChange: (id: string) => void | Promise<void>;
  onClose: () => void;
}) {
  const { value, error, readError, busy } = useOrchestration(projectId);
  const configuration = value?.snapshot.configuration;
  const currentTasks = value?.snapshot.tasks.filter(isCurrentTask) ?? [];
  const workCount = currentTasks.filter(task => task.group === "work" && !task.temporary).length;
  const blockedCount = currentTasks.filter(task => task.group === "blocked").length;
  const [limits, setLimits] = useState<{ workLimit?: string; blockedLimit?: string; waitForHuman?: boolean }>({});
  const workInput = limits.workLimit ?? String(configuration?.workLimit ?? "");
  const blockedInput = limits.blockedLimit ?? String(configuration?.blockedLimit ?? "");
  const waitForHuman = limits.waitForHuman ?? configuration?.waitForHuman ?? false;
  const changed = configuration != null && (
    waitForHuman !== Boolean(configuration.waitForHuman) ||
    workInput === "" || Number(workInput) !== configuration.workLimit ||
    blockedInput === "" || Number(blockedInput) !== configuration.blockedLimit
  );
  const [validation, setValidation] = useState<"invalid" | { work: number; blocked: number } | null>(null);
  const [navigationError, setNavigationError] = useState<unknown>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [queue, setQueue] = useState<{ loading: boolean; error: unknown; items: QueueObject[] }>({ loading: true, error: null, items: [] });
  const [queueRevision, setQueueRevision] = useState(0);
  const [rebuilding, setRebuilding] = useState(false);
  const titleId = useId();
  const validationId = useId();
  const workId = useId();
  const blockedId = useId();
  const pending = busy.has("control");
  const { locale } = useLocale();
  const copy = orchestrationCopy[locale];

  const queueGeneration = useRef(0);

  async function reloadQueue() {
    const generation = ++queueGeneration.current;
    setQueue(current => ({ ...current, loading: true, error: null }));
    try {
      const items = await readOrchestrationQueue(projectId);
      if (generation === queueGeneration.current) { setQueue({ loading: false, error: null, items }); setQueueRevision(current => current + 1); }
    } catch (error) {
      if (generation === queueGeneration.current) setQueue(current => ({ loading: false, error, items: current.items }));
      throw error;
    }
  }

  function applyReceipt(receipt: QueueReceipt) {
    queueGeneration.current += 1;
    setQueue(current => ({ ...current, loading: false, error: null, items: receipt.queue }));
    setQueueRevision(current => current + 1);
  }

  useEffect(() => {
    void reloadQueue().catch(() => undefined);
    return () => { queueGeneration.current += 1; };
  }, [projectId]);

  useEffect(() => {
    const stop = listen<string>("sdable-orchestration-updated", event => {
      if (event.payload === projectId) void reloadQueue().catch(() => {});
    });
    return () => { void stop.then(dispose => dispose(), () => {}); };
  }, [projectId]);

  async function rebuildQueue() {
    setRebuilding(true);
    await rebuildOrchestrationQueue(projectId).then(() => reloadQueue()).catch(() => undefined);
    setRebuilding(false);
  }

  async function reload(): Promise<void> {
    setRefreshing(true);
    try { await refresh(projectId); } finally { setRefreshing(false); }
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
    if (await control(projectId, "configure", { workLimit: work, blockedLimit: blocked, ...(limits.waitForHuman === undefined ? {} : {waitForHuman}) })) setLimits({});
  }

  return <Dialog onClose={onClose} labelledBy={titleId} className="orchestration-dialog-layer">
    <section className="confirmation-card orchestration-dialog">
      <DialogCloseButton label={copy.close} onClick={onClose} />
      <header className="orchestration-dialog__heading">
        <h2 id={titleId}>{copy.title}</h2>
        <button type="button" role="switch" className="orchestration-switch" aria-checked={value?.paused === false}
          disabled={!configuration || pending} onClick={() => void control(projectId, value?.paused ? "play" : "pause")}>
          {locale === "zh-CN" ? "自动推进" : "Auto-advance"}
        </button>
      </header>
      <DialogBody>
        <form className="orchestration-capacity" noValidate onSubmit={event => { event.preventDefault(); void save(); }}>
          <div className="orchestration-capacity__row">
            <h3>{copy.capacity}</h3>
            <label className="orchestration-capacity__field" htmlFor={workId}>{copy.workLimit}
              <input id={workId} type="number" min="1" step="1" required disabled={!configuration || pending}
                aria-invalid={validation != null} aria-describedby={validation ? validationId : undefined}
                value={workInput} onChange={event => editLimit("workLimit", event.target)} />
            </label>
            <label className="orchestration-capacity__field" htmlFor={blockedId}>{copy.blockLimit}
              <input id={blockedId} type="number" min="0" step="1" required disabled={!configuration || pending}
                aria-invalid={validation != null} aria-describedby={validation ? validationId : undefined}
                value={blockedInput} onChange={event => editLimit("blockedLimit", event.target)} />
            </label>
            {changed && <EditDecisionGroup className="edit-decision-group--inline" confirmType="submit" busy={pending}
              cancelLabel={copy.discard} confirmLabel={copy.save} onCancel={() => { setLimits({}); setValidation(null); }} />}
          </div>
          <label className="orchestration-capacity__review">
            <input type="checkbox" checked={waitForHuman} disabled={!configuration || pending}
              onChange={e => setLimits({...limits, waitForHuman:e.target.checked})} />
            {locale === "zh-CN" ? "推进到待验收后等我确认" : "Stop at Ready for my acceptance"}
          </label>
          {validation && <p id={validationId} role="alert">{validation === "invalid" ? copy.invalid : copy.minimumCapacity(validation.work, validation.blocked)}</p>}
        </form>
        <section className="orchestration-queue" aria-label={copy.queueLabel}>
          <header className="orchestration-tasks__heading"><h3>{copy.queue}</h3></header>
          <OrchestrationQueueBoard projectId={projectId} value={value} queue={queue.items} revision={queueRevision} loading={queue.loading}
            error={queue.error} onRetry={() => reloadQueue().catch(() => {})}
            onReceipt={applyReceipt}
            reload={reloadQueue} rebuilding={rebuilding} onRebuild={rebuildQueue} locale={locale}
            onOpenChange={id => void openChange(id)} />
        </section>
        {readError != null && <div className="orchestration-read-error">
          <ErrorProjection compact error={readError} locale={locale} fallback={copy.readFailed} />
          <ActionButton purpose="assist" type="button" busy={refreshing} onClick={() => void reload()}>{copy.retryRead}</ActionButton>
        </div>}
        <ErrorProjection compact error={navigationError} locale={locale} fallback={copy.openFailed} summary={copy.openFailed} />
        <ErrorProjection compact error={error ?? value?.failure} locale={locale} fallback={copy.readFailed} />
      </DialogBody>
    </section>
  </Dialog>;
}
