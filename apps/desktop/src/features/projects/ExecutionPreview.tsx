import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon, ScreenshotIcon, ChevronDownIcon } from "../../components/ui/icons";
import { useEffect, useRef, useState, type ReactNode } from "react";
import type { AttemptServiceBinding, RegisteredPreviewCapture } from "../../types/runtime";
import type { Locale, Translation } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { isGitMaterialChange } from "../../lib/lifecycleResult";
import { PreviewCaptureCard } from "./PreviewCaptureCard";
import "./ExecutionPreview.scss";

type Props = {
  lifecycle?: ReactNode; progress?: ReactNode; browser?: (visible: boolean) => ReactNode; emptyMessage?: string | undefined;
  visible?: boolean;
  captures: RegisteredPreviewCapture[];
  services: AttemptServiceBinding[]; selected?: AttemptServiceBinding | null;
  locale: Locale; t: Translation;
  busy: boolean; presenting: boolean; captureFeedback?: unknown;
  onService: (id: string) => void; onRefresh: () => void;
  onCapture: () => void; onPresent: () => void; onDeleteCapture: (id: string) => void;
};

export function ExecutionPreview(p: Props) {
  const [tab, setTab] = useState<"picture" | "captures">("picture");
  const [expanded, setExpanded] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const zh = p.locale === "zh-CN";
  const service = p.selected;
  const native = service?.preview?.presentation === "nativeWindow";
  const web = service?.preview?.presentation === "embeddedWeb";
  const captures = p.captures;
  const ready = service?.state === "ready" && service.preview?.state === "ready";
  const canExpand = ready && service?.preview?.capabilities?.expand === true;
  useEffect(() => {
    if (!canExpand && expanded && dialog.current) {
      dialog.current.close();
      dialog.current.show();
      setExpanded(false);
    }
  }, [canExpand, expanded]);
  function expand() {
    if (!dialog.current) return;
    if (expanded) { dialog.current.close(); dialog.current.show(); } else { dialog.current.close(); dialog.current.showModal(); }
    setExpanded(!expanded);
  }
  return <dialog ref={dialog} open className={`execution-preview${expanded ? " execution-preview--expanded" : ""}`} onCancel={(event) => { event.preventDefault(); expand(); }} aria-label={p.t.previewRuntimeTitle}>
    <header className="execution-preview__toolbar">
      <nav aria-label={p.t.previewRuntimeTitle}>
        <div className="execution-preview__service-picker">
          <button type="button" aria-pressed={tab === "picture"} onClick={() => setTab("picture")} title={service ? `Attempt ${service.attemptId} · ${service.serviceId}` : undefined}>{zh ? "画面" : "Picture"}<ChevronDownIcon size={12} /></button>
          <div className="execution-preview__service-menu">
            <label>{p.t.runtimeTitle}<select aria-label={p.t.runtimeTitle} value={service?.serviceId ?? ""} onChange={(event) => { p.onService(event.target.value); setTab("picture"); }}>
              {!service && <option value="">{zh ? "无预览服务" : "No preview service"}</option>}
              {p.services.filter((item) => item.preview).map((item) => <option key={item.serviceId} value={item.serviceId}>{item.serviceId} · {p.t.previewStateLabel(item.state)}</option>)}
            </select></label>
          </div>
        </div>
        <button type="button" aria-pressed={tab === "captures"} onClick={() => setTab("captures")}>{zh ? "截图" : "Captures"} · {captures.length}</button>
      </nav>
      {native && <IconButton purpose="assist" label={p.t.previewRefresh} onClick={p.onRefresh} disabled={!service || p.busy}><RefreshIcon size={14} aria-hidden="true" /></IconButton>}
      {native && ready && <ActionButton purpose="assist" onClick={p.onPresent} disabled={p.presenting || p.busy || service?.state !== "ready"}>{p.t.tauriPreviewShowWindow}</ActionButton>}
      {canExpand && <ActionButton purpose="assist" onClick={expand}>{expanded ? (zh ? "收起" : "Collapse") : (zh ? "展开预览" : "Expand preview")}</ActionButton>}
      <div className="execution-preview__controls">
        {p.lifecycle}
        <span className="execution-preview__divider" aria-hidden="true" />
        <IconButton label={p.busy ? p.t.previewCapturing : p.t.previewCapture} purpose="assist" onClick={p.onCapture} disabled={!ready || p.busy}><ScreenshotIcon /></IconButton>
      </div>
    </header>
    {isGitMaterialChange(p.captureFeedback) && <ErrorProjection error={p.captureFeedback} locale={p.locale} />}
    {p.progress}
    {service?.state !== "ready" && <p role="status">{service ? p.t.previewStateLabel(service.state) : (p.emptyMessage ?? (zh ? "当前 Attempt 没有可预览服务" : "No preview service for this Attempt"))}</p>}
    <section hidden={tab !== "picture"} className="execution-preview__picture">
      {web && ready && p.browser?.(p.visible !== false && tab === "picture")}
      {native && p.busy && <div className="execution-preview__busy" role="status">{p.t.previewAgentOperating}</div>}
    </section>
    <section hidden={tab !== "captures"} className="execution-preview__captures">
      {captures.length ? [...captures].reverse().map((registered) => <PreviewCaptureCard key={`${registered.attemptId}:${registered.capture.id}`} registered={registered} t={p.t} locale={p.locale} onDelete={() => p.onDeleteCapture(registered.capture.id)} />) : <p>{p.t.previewNoCaptures}</p>}
    </section>
  </dialog>;
}
