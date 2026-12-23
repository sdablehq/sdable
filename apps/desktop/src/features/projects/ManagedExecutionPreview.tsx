import { startupCheckFailure, type StartupCheckPresentation } from "./startupChecks";
import { TooltipIcon } from "../../components/ui/TooltipIcon";
import { useEffect, useRef, useState, type ComponentProps } from "react";
import { listen } from "../../lib/events";
import { isDesktopShellAvailable } from "../../lib/desktop";
import type { ActionExecution } from "../../types/action";
import { IconButton } from "../../components/ui/IconButton";
import { PlayIcon, PauseIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { ExecutionProgress } from "../actions/ExecutionProgress";
import { ExecutionProgressDialog } from "../actions/ActionExecutionDialog";
import { ExecutionPreview } from "./ExecutionPreview";
import { isServiceExecution } from "../actions/executionReadMerge";
import { PreviewBrowserPanel } from "./previewBrowser/PreviewBrowserPanel";
import { ExecutionUnreadyDialog } from "./ExecutionUnreadyDialog";
import { previewActivityIdentity } from "../../state/project/previewActivity";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import type { ProjectStore } from "../../state/project/projectStore";
import { emptyRuntimeRead, previewActionIdentity, previewRuntimeIdentity, type RuntimeTarget } from "../../state/project/runtimeData";
import { invalidatePreviewRuntime, publishRuntimeExecutionEvent, readPreviewRuntime, retainPreviewRuntime, runPreviewRuntimeAction } from "../../state/project/runtimeReads";

type Props = Omit<ComponentProps<typeof ExecutionPreview>, "browser"> & {
  projectId: string;
  changeId: string;
  visible?: boolean;
  previewActivityKnown: boolean;
  previewTakeoverPending: boolean;
  onOpenPreviewSettings: () => void;
};

export function ManagedExecutionPreview(p: Props) {
  const scope = useProjectScope(p.projectId);
  const detail = useStore(scope.store, state => state.details[p.changeId]?.value);
  const bindings = useStore(scope.store, state => state.facts.attemptServices);
  const attemptId = detail?.attempt?.id ?? detail?.change.attemptId
    ?? p.selected?.attemptId ?? p.services[0]?.attemptId ?? null;
  const binding = bindings.find(value => value.changeId === p.changeId && value.attemptId === attemptId)
    ?? (p.selected?.attemptId === attemptId ? p.selected : null);
  const target: RuntimeTarget = { changeId: p.changeId, attemptId, basisDigest: binding?.runtimeBasisDigest ?? null };
  return <ManagedPreviewTarget key={`${p.projectId}:${previewRuntimeIdentity(target)}`} {...p} scope={scope} target={target}
    reviewKey={detail?.change.stage === "Ready" && detail.change.requirementKeys?.length
      ? JSON.stringify([p.projectId, p.changeId, detail.change.candidateBasis]) : undefined} />;
}

function ManagedPreviewTarget(p: Props & { scope: ProjectStore; target: RuntimeTarget }) {
  const { scope, target } = p;
  const [displayedQuery, setDisplayedQuery] = useState(previewRuntimeIdentity(target));
  const statusRead = useStore(scope.store, state => state.runtime.previews[displayedQuery] ?? emptyRuntimeRead);
  const pollingRead = useStore(scope.store, state => state.runtime.previews[previewRuntimeIdentity(target)] ?? emptyRuntimeRead);
  const snapshot = statusRead.value;
  const captureKey = p.selected && `capture:${previewActivityIdentity(p.selected)}`;
  const captureFeedback = useStore(scope.store, state => captureKey ? state.operations.tasks[captureKey]?.error : null);
  const [executionId, setExecutionId] = useState<string | null>(null);
  const execution = useStore(scope.store, state => state.facts.executions.find(value => value.id === executionId) ?? null);
  const bindings = useStore(scope.store, state => state.facts.attemptServices);
  const services = bindings.filter(value => value.projectId === p.projectId && value.changeId === target.changeId
    && (!target.attemptId || value.attemptId === target.attemptId));
  const startPending = useStore(scope.store, state => state.operations.tasks[previewActionIdentity(target, "start")]?.pending ?? false);
  const stopPending = useStore(scope.store, state => state.operations.tasks[previewActionIdentity(target, "stop")]?.pending ?? false);
  const [progressOpen, setProgressOpen] = useState(false);
  useEffect(() => progressOpen && executionId ? scope.retainExecution(executionId) : undefined, [scope, progressOpen, executionId]);
  const [requesting, setRequesting] = useState(false);
  const [listenerFailed, setListenerFailed] = useState(false);
  const readError = pollingRead.error ?? statusRead.error;
  const readFailed = listenerFailed || readError != null;
  const [unreadyComponents, setUnreadyComponents] = useState<StartupCheckPresentation | null>(null);
  const zh = p.locale === "zh-CN";
  const mounted = useRef(true);
  const executionIdRef = useRef<string | null>(null);
  const readGeneration = useRef(0);
  const pendingAction = useRef(false);
  const exactReadLease = useRef<(() => void) | null>(null);
  function selectExecution(id: string | null) { executionIdRef.current = id; setExecutionId(id); }
  useEffect(() => {
    mounted.current = true;
    if (!isDesktopShellAvailable()) return () => { mounted.current = false; };
    const releasePreview = retainPreviewRuntime(scope, target);
    return () => {
      mounted.current = false;
      exactReadLease.current?.();
      exactReadLease.current = null;
      releasePreview();
    };
  }, [scope, target.changeId, target.attemptId, target.basisDigest]);

  useEffect(() => {
    if (!isDesktopShellAvailable() || p.visible === false) return;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let unlisten: (() => void) | undefined;
    let inFlight: Promise<void> | null = null;
    async function read() {
      if (disposed) return;
      if (inFlight) return inFlight;
      if (timer) clearTimeout(timer);
      const task = (async () => {
        while (!disposed) {
          const requested = readGeneration.current;
          const next = await readPreviewRuntime(scope, target, undefined, false, () => !disposed);
          if (disposed) return;
          if (requested !== readGeneration.current) continue;
          if (next && !pendingAction.current) {
            setDisplayedQuery(previewRuntimeIdentity(target));
            exactReadLease.current?.();
            exactReadLease.current = null;
            selectExecution(next.executionId);
          }
          break;
        }
      })();
      inFlight = task;
      try { await task; }
      finally {
        if (inFlight === task) inFlight = null;
        if (!disposed) timer = setTimeout(() => void read(), 1000);
      }
    }
    void listen<ActionExecution>("sdable-action-execution-progress", ({ payload }) => {
      if (disposed || payload.projectId !== p.projectId || payload.changeId !== target.changeId || !isServiceExecution(payload)
        || (target.attemptId && payload.attemptId && payload.attemptId !== target.attemptId)) return;
      readGeneration.current += 1;
      invalidatePreviewRuntime(scope, target);
      publishRuntimeExecutionEvent(scope, target, payload);
      if (executionIdRef.current !== payload.id) void read();
    }).then(dispose => {
      if (disposed) { dispose(); return; }
      unlisten = dispose;
      setListenerFailed(false);
      void read();
    }).catch(() => { if (!disposed) setListenerFailed(true); });
    return () => {
      disposed = true;
      if (timer) clearTimeout(timer);
      unlisten?.();
    };
  }, [scope, target.changeId, target.attemptId, target.basisDigest, p.visible]);

  async function act(action: "start" | "stop") {
    let releaseExact: (() => void) | null = null;
    readGeneration.current += 1;
    pendingAction.current = true;
    setProgressOpen(true); selectExecution(null);
    setRequesting(true);
    try {
      const receipt = await runPreviewRuntimeAction(scope, target, action);
      if ("unready" in receipt) {
        if (mounted.current) { setProgressOpen(false); setUnreadyComponents(receipt.unready); }
        return;
      }
      const exactReadGeneration = readGeneration.current;
      if (mounted.current) releaseExact = retainPreviewRuntime(scope, target, receipt.executionId);
      const next = await readPreviewRuntime(scope, target, receipt.executionId, true);
      if (mounted.current && next) {
        if (exactReadGeneration === readGeneration.current) {
          setDisplayedQuery(previewRuntimeIdentity(target, receipt.executionId));
          exactReadLease.current?.();
          exactReadLease.current = releaseExact;
          releaseExact = null;
        }
        const current = scope.store.getState().facts.executions.find(value => value.id === executionIdRef.current);
        const exact = scope.store.getState().facts.executions.find(value => value.id === next.executionId);
        if (exact && (!current || current.id === exact.id || exact.startedAtMs >= current.startedAtMs)) selectExecution(exact.id);
      }
    }
    catch (reason) {
      if (mounted.current) {
        const report = startupCheckFailure(reason, p.t.unknownError);
        if (report) { setProgressOpen(false); setUnreadyComponents(report); }
      }
    }
    finally {
      releaseExact?.();
      if (mounted.current) { pendingAction.current = false; setRequesting(false); }
    }
  }
  const selected = services.find((service) => service.serviceId === p.selected?.serviceId) ?? services.find((service) => service.preview) ?? null;
  const operating = requesting || startPending || stopPending || snapshot?.operating || execution?.status === "active";
  const missingTargets = snapshot?.hasStartTargets === false;
  const started = services.some((service) => service.state !== "pending" && service.state !== "stopped");
  const browser = (visible: boolean) => selected?.state === "ready" && selected.preview?.state === "ready" && selected.preview.presentation === "embeddedWeb"
    ? <PreviewBrowserPanel key={`${selected.attemptId}:${selected.serviceId}`} projectId={p.projectId} attemptId={selected.attemptId}
      serviceId={selected.serviceId} locale={p.locale} activityKnown={p.previewActivityKnown}
      automationBusy={p.busy} takeoverPending={p.previewTakeoverPending} visible={visible} />
    : null;
  return <><ExecutionPreview {...p} captureFeedback={captureFeedback} emptyMessage={missingTargets ? (zh ? "当前预览没有服务目标。请为此 Change 选择服务，或配置项目默认服务；已冻结的 Attempt 保留原服务选择。" : "No service targets for this Preview. Select services for this Change or configure Project defaults; a frozen Attempt keeps its original selection.") : undefined} services={services} selected={selected} browser={browser}
    progress={<>{p.progress}{readError != null && <ErrorProjection error={readError} locale={p.locale} compact />}</>}
    lifecycle={<>
      {started
        ? <IconButton label={zh ? "停止预览" : "Stop Preview"} purpose="advance" disabled={!isDesktopShellAvailable() || readFailed || operating} onClick={() => void act("stop")}><PauseIcon /></IconButton>
        : <IconButton label={zh ? "启动预览" : "Start Preview"} purpose="advance" disabled={!isDesktopShellAvailable() || !snapshot?.hasStartTargets || readFailed || operating} onClick={() => void act("start")}><PlayIcon /></IconButton>}
      {started && snapshot?.configurationChanged && <TooltipIcon tone="warning"
        label={zh ? "预览配置已更新" : "Preview configuration changed"}
        content={zh ? "预览仍在使用启动时的配置。停止后再次启动，即可应用当前服务配置。" : "Preview is using its startup configuration. Stop and start it again to apply the current service configuration."} />}
      {execution && <ActionButton purpose="assist" onClick={() => setProgressOpen(true)}>{zh ? "查看进度" : "View progress"}</ActionButton>}
    </>} />
    {progressOpen && execution && <ExecutionProgressDialog execution={execution} locale={p.locale} onClose={() => setProgressOpen(false)}><ExecutionProgress execution={execution} locale={p.locale} /></ExecutionProgressDialog>}
    {unreadyComponents && <ExecutionUnreadyDialog components={unreadyComponents.components} checks={unreadyComponents.checks} failure={unreadyComponents.failure} t={p.t}
      onClose={() => setUnreadyComponents(null)} onOpenSettings={() => { setUnreadyComponents(null); p.onOpenPreviewSettings(); }} />}
  </>;
}
