import { WorkSurface } from "../../components/ui/WorkSurface";
import { WorkPair } from "../../components/ui/WorkPair";
import { PreviewTools } from "../../components/preview/PreviewTools";
import { usePreviewConversation } from "../../components/preview/PreviewConversation";
import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon, ScreenshotIcon, ChevronDownIcon } from "../../components/ui/icons";
import { useEffect, useState, type ReactNode } from "react";
import { useWorkViewport, WorkZoom } from "../../components/ui/WorkViewport";
import type { AttemptServiceBinding, RegisteredPreviewCapture } from "../../types/runtime";
import type { Locale, Translation } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { isGitMaterialChange } from "../../lib/lifecycleResult";
import { PreviewAnnotation, type AnnotatedScene } from "./previewAnnotation";
import { PreviewCaptureCard } from "./PreviewCaptureCard";
import "./ExecutionPreview.scss";

type Props = {
  changeId?: string;
  comparison?: ReactNode;
  reviewKey?: string | undefined;
  lifecycle?: ReactNode; progress?: ReactNode; browser?: (visible: boolean) => ReactNode; emptyMessage?: string | undefined;
  visible?: boolean;
  captures: RegisteredPreviewCapture[];
  services: AttemptServiceBinding[]; selected?: AttemptServiceBinding | null;
  locale: Locale; t: Translation;
  previewTakeoverPending?: boolean;
  busy: boolean; presenting: boolean; captureFeedback?: unknown;
  onService: (id: string) => void; onRefresh: () => void;
  onCapture: () => void; onPresent: (takeover?: boolean) => void; onDeleteCapture: (id: string) => void;
};

export function ExecutionPreview(p: Props) {
  const [tab, setTab] = useState<"picture" | "captures" | "compare">("picture");
  const [annotation,setAnnotation] = useState<(AnnotatedScene & {key:string}) | null>(null);
  const [opened, setOpened] = useState(false);
  useEffect(() => {
    if (!p.comparison) {
      setOpened(false);
      if (tab === "compare") setTab("picture");
    }
  }, [p.comparison, tab]);
  const zh = p.locale === "zh-CN";
  const service = p.selected;
  const conversation = usePreviewConversation(p.changeId ? { change: p.changeId } : null, zh, p.t.discussion, !!p.changeId && p.visible !== false);
  const native = service?.preview?.presentation === "nativeWindow";
  const web = service?.preview?.presentation === "embeddedWeb";
  const captures = p.captures;
  const ready = service?.state === "ready" && service.preview?.state === "ready";
  const canExpand = tab === "picture" ? ready && service?.preview?.capabilities?.expand === true
    : tab === "compare" ? Boolean(p.comparison) : captures.length > 0;
  const view = useWorkViewport(canExpand && p.visible !== false);
  const [toolsLeft, setToolsLeft] = useState(false);
  const capture = <IconButton label={p.busy ? p.t.previewCapturing : p.t.previewCapture} purpose="assist"
    onClick={p.onCapture} disabled={!ready || p.busy}><ScreenshotIcon /></IconButton>;
  const tools = canExpand && <PreviewTools zh={zh} left={toolsLeft} setLeft={setToolsLeft} multiple={false}
    zoom={<WorkZoom zh={zh} {...view} />} more={null}>
    {conversation.toggle}
    {capture}
  </PreviewTools>;
  const key = p.reviewKey;
  const annotationActions = key && p.comparison ? {
    draft:annotation?.key===key?annotation:null,
    propose:(scene:string,comment:string)=>{
      setAnnotation({id:crypto.randomUUID(),key,scene,comment});
      setOpened(true);
      setTab("compare");
    },
    clear:()=>setAnnotation(null),
    ...(conversation.available && { discuss: (quote?: string) => void conversation.open(quote) }),
  }:null;
  return <PreviewAnnotation.Provider value={annotationActions}><dialog {...view.dialog} className={`work-viewport execution-preview${view.expanded ? " execution-preview--expanded" : ""}`} aria-label={p.t.previewRuntimeTitle}>
    <header className="execution-preview__toolbar" data-tauri-drag-region>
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
        {p.comparison && <button type="button" aria-pressed={tab === "compare"} onClick={() => { setOpened(true); setTab("compare"); }}>
          {zh ? "对照与反馈" : "Compare & review"}</button>}
      </nav>
      {native && <IconButton purpose="assist" label={p.t.previewRefresh} onClick={p.onRefresh} disabled={!service || p.busy}><RefreshIcon size={14} aria-hidden="true" /></IconButton>}
      {native && ready && <ActionButton purpose="assist" onClick={() => p.onPresent(p.busy || p.previewTakeoverPending === true)} disabled={p.presenting || service?.state !== "ready"}>
        {p.previewTakeoverPending ? (zh ? "重试接管" : "Retry takeover") : p.busy ? (zh ? "停止 Agent 并接管" : "Stop agent and take control") : p.t.tauriPreviewShowWindow}</ActionButton>}
      <div className="execution-preview__controls">
        {p.lifecycle}
        {!canExpand && <><span className="execution-preview__divider" aria-hidden="true" />{capture}{conversation.toggle}</>}
      </div>
    </header>
    {isGitMaterialChange(p.captureFeedback) && <ErrorProjection error={p.captureFeedback} locale={p.locale} />}
    {p.progress}
    <WorkPair {...conversation.pair} tools={tools} toolsLeft={toolsLeft}>
      <WorkSurface zh={zh} selected="runtime" items={[{id:"runtime",label:p.t.previewRuntimeTitle,body:<>
      {tab === "picture" && service?.state !== "ready" && <p role="status">{service ? p.t.previewStateLabel(service.state) : (p.emptyMessage ?? (zh ? "当前 Attempt 没有可预览服务" : "No preview service for this Attempt"))}</p>}
      <section hidden={tab !== "picture"} className="execution-preview__picture">
        {web && ready && p.browser?.(p.visible !== false && tab === "picture")}
        {native && p.busy && <div className="execution-preview__busy" role="status">{p.t.previewAgentOperating}</div>}
      </section>
      {opened && p.comparison && <section className="preview-comparison" hidden={tab !== "compare"}>{p.comparison}</section>}
      <section hidden={tab !== "captures"} className="execution-preview__captures">
        {captures.length ? [...captures].reverse().map((registered) => <PreviewCaptureCard key={`${registered.attemptId}:${registered.capture.id}`} registered={registered} t={p.t} locale={p.locale} onDelete={() => p.onDeleteCapture(registered.capture.id)} />) : <p>{p.t.previewNoCaptures}</p>}
      </section>
      </>}]} />
    </WorkPair>
  </dialog></PreviewAnnotation.Provider>;
}
