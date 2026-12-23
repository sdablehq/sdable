import { useContext, useEffect, useLayoutEffect, useRef, useState, type ClipboardEvent, type KeyboardEvent, type PointerEvent, type WheelEvent } from "react";
import { ActionButton } from "../../../components/ui/ActionButton";
import { IconButton } from "../../../components/ui/IconButton";
import { AreaNote } from "../../../components/ui/AreaNote";
import { PreviewAnnotation } from "../previewAnnotation";
import { EditIcon, RefreshIcon } from "../../../components/ui/icons";
import { ErrorProjection } from "../../../components/ui/ErrorProjection";
import type { Locale } from "../../../i18n/locales";
import { copyText } from "../../../lib/clipboard";
import type { PreviewBrowserInput, PreviewBrowserInputResult, PreviewBrowserTarget } from "@sdable/preview-contracts/browser-protocol";
import { displayPoint } from "./displayPoint";
import { usePreviewBrowserSession } from "./usePreviewBrowserSession";
import "./PreviewBrowserPanel.scss";

type Props = {
  projectId: string;
  attemptId: string;
  serviceId: string;
  locale: Locale;
  activityKnown: boolean;
  automationBusy: boolean;
  takeoverPending: boolean;
  visible: boolean;
};

function pointerButton(button: number): "left" | "middle" | "right" {
  return button === 1 ? "middle" : button === 2 ? "right" : "left";
}

export function PreviewBrowserPanel(p: Props) {
  const browser = usePreviewBrowserSession(p.projectId, p.attemptId, p.serviceId, p.visible);
  const zh = p.locale === "zh-CN";
  const annotation=useContext(PreviewAnnotation);
  const [marking,setMarking]=useState(false);
  const [address, setAddress] = useState("");
  const [localError, setLocalError] = useState<unknown>(null);
  const [proxyPosition, setProxyPosition] = useState({ x: 8, y: 8 });
  const surfaceRef = useRef<HTMLDivElement>(null);
  const proxyRef = useRef<HTMLTextAreaElement>(null);
  const composingRef = useRef(false);
  const pendingRef = useRef<Promise<unknown>>(Promise.resolve());
  const blockedRef = useRef(false);
  const controlAttemptRef = useRef(0);
  const inputScopeRef = useRef<{ allowed: boolean; instance: string; pageId: string | null; revision: number | null } | null>(null);
  const lastMoveRef = useRef(0);
  const pointerRef = useRef<{ id: number; button: "left" | "middle" | "right"; target: PreviewBrowserTarget } | null>(null);
  const view = browser.view;
  const currentTarget = view ? { pageId: view.pageId, viewRevision: view.viewRevision } : null;
  const canInput = p.visible && browser.connection === "connected" && Boolean(view?.frame) && p.activityKnown && !p.automationBusy && !p.takeoverPending && !browser.takingOver && !browser.inputError;

  function invalidateQueuedInput() {
    browser.invalidateInput();
    pendingRef.current = Promise.resolve();
  }

  useLayoutEffect(() => {
    const previous = inputScopeRef.current;
    const next = { allowed: canInput, instance: `${p.projectId}\u0000${p.attemptId}\u0000${p.serviceId}`, pageId: currentTarget?.pageId ?? null, revision: currentTarget?.viewRevision ?? null };
    if (previous && (previous.allowed !== next.allowed || previous.instance !== next.instance || previous.pageId !== next.pageId || previous.revision !== next.revision)) {
      invalidateQueuedInput();
    }
    inputScopeRef.current = next;
  }, [canInput, currentTarget?.pageId, currentTarget?.viewRevision, p.projectId, p.attemptId, p.serviceId]);
  useEffect(() => () => { controlAttemptRef.current += 1; invalidateQueuedInput(); }, []);

  useEffect(() => setAddress(view?.url ?? ""), [view?.url]);
  useEffect(()=>{ setMarking(false); },[view?.pageId,view?.url,p.visible]);
  useEffect(() => {
    const pointer = pointerRef.current;
    if (pointer && surfaceRef.current?.hasPointerCapture(pointer.id)) surfaceRef.current.releasePointerCapture(pointer.id);
    pointerRef.current = null;
    composingRef.current = false;
    if (!canInput) proxyRef.current?.blur();
  }, [view?.pageId, view?.viewRevision, canInput]);

  function enqueue(target: PreviewBrowserTarget, input: PreviewBrowserInput, generation = browser.inputGeneration()): Promise<PreviewBrowserInputResult> {
    const task = pendingRef.current.then(async () => {
      const scope = inputScopeRef.current;
      if (generation !== browser.inputGeneration() || !scope?.allowed || scope.pageId !== target.pageId || scope.revision !== target.viewRevision) {
        throw new Error("Preview input belongs to an obsolete control generation");
      }
      if (blockedRef.current) throw new Error("Preview input stopped after a failed operation; reconnect or take control before retrying");
      return browser.input(target, input, generation);
    });
    pendingRef.current = task.catch((failure: unknown) => {
      if (generation === browser.inputGeneration()) {
        blockedRef.current = true;
        setLocalError(failure);
      }
    });
    return task;
  }

  function submit(input: PreviewBrowserInput): void {
    if (!canInput || !currentTarget) return;
    void enqueue(currentTarget, input).catch(() => undefined);
  }

  function point(event: { clientX: number; clientY: number }, clamp = false) {
    const surface = surfaceRef.current;
    if (!surface || !view) return null;
    return displayPoint(surface.getBoundingClientRect(), view.viewport, event.clientX, event.clientY, clamp);
  }

  function onPointerDown(event: PointerEvent<HTMLDivElement>) {
    if (!canInput || !currentTarget) return;
    const at = point(event);
    if (!at) return;
    event.preventDefault();
    const rect = surfaceRef.current!.getBoundingClientRect();
    setProxyPosition({ x: event.clientX - rect.left, y: event.clientY - rect.top });
    proxyRef.current?.focus({ preventScroll: true });
    surfaceRef.current?.setPointerCapture(event.pointerId);
    const button = pointerButton(event.button);
    pointerRef.current = { id: event.pointerId, button, target: currentTarget };
    void enqueue(currentTarget, { kind: "mouseDown", ...at, button, clickCount: event.detail || 1 }).catch(() => undefined);
  }

  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    const pointer = pointerRef.current;
    if (!pointer && (!canInput || !currentTarget)) return;
    const now = performance.now();
    if (!pointer && now - lastMoveRef.current < 32) return;
    const at = point(event, Boolean(pointer));
    if (!at) return;
    lastMoveRef.current = now;
    void enqueue(pointer?.target ?? currentTarget!, { kind: "mouseMove", ...at }).catch(() => undefined);
  }

  function finishPointer(event: PointerEvent<HTMLDivElement>) {
    const pointer = pointerRef.current;
    if (!pointer || pointer.id !== event.pointerId) return;
    const at = point(event, true);
    pointerRef.current = null;
    if (surfaceRef.current?.hasPointerCapture(event.pointerId)) surfaceRef.current.releasePointerCapture(event.pointerId);
    if (at) void enqueue(pointer.target, { kind: "mouseUp", ...at, button: pointer.button }).catch(() => undefined);
  }

  function onWheel(event: WheelEvent<HTMLDivElement>) {
    if (!canInput || !currentTarget) return;
    const at = point(event);
    if (!at) return;
    event.preventDefault();
    const scale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? view!.viewport.height : 1;
    void enqueue(currentTarget, { kind: "mouseMove", ...at }).catch(() => undefined);
    void enqueue(currentTarget, { kind: "wheel", deltaX: event.deltaX * scale, deltaY: event.deltaY * scale }).catch(() => undefined);
  }

  function clipboardShortcut(event: KeyboardEvent<HTMLTextAreaElement>): "copy" | "cut" | "paste" | null {
    if (!event.metaKey && !event.ctrlKey) return null;
    switch (event.key.toLowerCase()) {
      case "c": return "copy";
      case "x": return "cut";
      case "v": return "paste";
      default: return null;
    }
  }

  async function transferSelection(cut: boolean) {
    if (!canInput || !currentTarget) return;
    const generation = browser.inputGeneration();
    try {
      const copied = await enqueue(currentTarget, { kind: "copy" }, generation);
      if (generation !== browser.inputGeneration()) return;
      if (copied.clipboardText === undefined) throw new Error("Preview copy returned no text");
      await copyText(copied.clipboardText, { locale: p.locale, title: zh ? "复制预览选中文本" : "Copy Preview selection" });
      if (generation !== browser.inputGeneration()) return;
      if (cut) await enqueue(currentTarget, { kind: "cut" }, generation);
      setLocalError(null);
    } catch (failure) { if (generation === browser.inputGeneration()) setLocalError(failure); }
  }

  function onKeyDown(event: KeyboardEvent<HTMLTextAreaElement>) {
    if(event.key==="Escape" && !event.nativeEvent.isComposing && event.currentTarget.closest("dialog:modal")) return;
    if (!canInput) { event.preventDefault(); return; }
    if (composingRef.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return;
    const clipboard = clipboardShortcut(event);
    if (clipboard === "copy" || clipboard === "cut") {
      event.preventDefault();
      void transferSelection(clipboard === "cut");
      return;
    }
    if (clipboard === "paste") return;
    event.preventDefault();
    submit({ kind: "keyDown", key: event.key });
  }

  function onKeyUp(event: KeyboardEvent<HTMLTextAreaElement>) {
    if(event.key==="Escape" && event.currentTarget.closest("dialog:modal")) return;
    if (!canInput) { event.preventDefault(); return; }
    if (composingRef.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return;
    if (clipboardShortcut(event)) { event.preventDefault(); return; }
    event.preventDefault();
    submit({ kind: "keyUp", key: event.key });
  }

  function onPaste(event: ClipboardEvent<HTMLTextAreaElement>) {
    event.preventDefault();
    if (!canInput) return;
    submit({ kind: "paste", text: event.clipboardData.getData("text/plain") });
  }

  function reconnect() {
    controlAttemptRef.current += 1;
    invalidateQueuedInput();
    blockedRef.current = false;
    setLocalError(null);
    browser.reconnect();
  }

  async function takeover() {
    invalidateQueuedInput();
    const attempt = ++controlAttemptRef.current;
    try {
      await browser.takeover();
      if (attempt !== controlAttemptRef.current) return;
      blockedRef.current = false;
      setLocalError(null);
    } catch (failure) { if (attempt === controlAttemptRef.current) setLocalError(failure); }
  }

  const status = browser.connection === "connecting"
    ? (zh ? "正在连接预览画面…" : "Connecting to Preview…")
    : browser.connection === "disconnected"
      ? (zh ? "预览画面已断开；原画面已过时。" : "Preview display disconnected; the last frame is stale.")
      : p.takeoverPending || browser.takingOver
        ? (zh ? "正在等待 Agent 操作收尾并交还控制权…" : "Waiting for Agent operations to settle before takeover…")
        : p.automationBusy
          ? (zh ? "预览操作正在占用此页面。" : "A Preview operation is using this page.")
          : !p.activityKnown
            ? (zh ? "正在确认页面控制状态…" : "Checking page control state…")
          : !view?.frame
            ? (zh ? "正在等待当前页面画面…" : "Waiting for a frame from the current page…")
            : null;

  return <div className="preview-browser">
    <div className="preview-browser__toolbar">
      <input aria-label={zh ? "当前页面地址" : "Current page address"} title={view?.url ?? ""} value={address} disabled={!canInput}
        onChange={(event) => setAddress(event.target.value)} onKeyDown={(event) => {
          if (event.key !== "Enter" || !canInput) return;
          event.preventDefault();
          submit({ kind: "navigate", url: address });
        }} />
      <IconButton purpose="assist" label={zh ? "刷新页面" : "Reload page"} disabled={!canInput} onClick={() => submit({ kind: "reload" })}><RefreshIcon aria-hidden="true" /></IconButton>
      {annotation && <IconButton purpose="assist" label={annotation.draft?(zh?"有待确认的标记":"Review the pending annotation"):(zh?"标记修改位置":"Mark feedback area")}
        aria-pressed={marking} disabled={!canInput||!!annotation.draft} onClick={()=>setMarking(!marking)}><EditIcon/></IconButton>}
      {browser.connection === "disconnected" || Boolean(browser.inputError)
        ? <ActionButton purpose="assist" onClick={reconnect}>{zh ? "重新连接" : "Reconnect"}</ActionButton>
        : null}
      {(p.automationBusy || p.takeoverPending || Boolean(browser.inputError)) && browser.connection === "connected" &&
        <ActionButton purpose="assist" disabled={browser.takingOver} onClick={() => void takeover()}>{zh ? "接管操作" : "Take control"}</ActionButton>}
    </div>
    {view && view.tabs.length > 1 && <nav className="preview-browser__tabs" aria-label={zh ? "浏览器标签页" : "Browser tabs"}>
      {view.tabs.map((tab) => <button type="button" key={tab.id} aria-current={tab.selected ? "page" : undefined} disabled={!canInput}
        title={tab.url} onClick={() => submit({ kind: "selectTab", id: tab.id })}>{tab.title || tab.url || (zh ? "无标题" : "Untitled")}</button>)}
    </nav>}
    {(Boolean(browser.error) || Boolean(browser.inputError) || Boolean(localError)) && <ErrorProjection compact locale={p.locale}
      error={localError ?? browser.inputError ?? browser.error} fallback={zh ? "预览操作失败" : "Preview operation failed"} />}
    <div className="preview-browser__stage">
      <div ref={surfaceRef} className="preview-browser__surface" role="application" aria-label={zh ? "可操作的预览画面" : "Interactive Preview display"}
        onPointerDown={onPointerDown} onPointerMove={onPointerMove} onPointerUp={finishPointer} onPointerCancel={finishPointer}
        onWheel={onWheel} onContextMenu={(event) => event.preventDefault()}>
        {view?.frame && <img src={`data:${view.frame.mimeType};base64,${view.frame.data}`} alt={zh ? "当前页面实时画面" : "Live current page"} draggable={false} />}
      </div>
      <textarea ref={proxyRef} className="preview-browser__input-proxy" aria-label={zh ? "预览键盘输入" : "Preview keyboard input"}
        style={{ left: proxyPosition.x, top: proxyPosition.y }}
        onBlur={() => submit({ kind: "releaseInput" })}
        onCompositionStart={() => { composingRef.current = true; }}
        onCompositionEnd={(event) => {
          composingRef.current = false;
          if (event.data) submit({ kind: "insertText", text: event.data });
          event.currentTarget.value = "";
        }}
        onInput={(event) => { if (!composingRef.current) event.currentTarget.value = ""; }}
        onKeyDown={onKeyDown} onKeyUp={onKeyUp} onCopy={(event) => { event.preventDefault(); void transferSelection(false); }}
        onCut={(event) => { event.preventDefault(); void transferSelection(true); }} onPaste={onPaste} />
      {marking && annotation && canInput && view && <AreaNote zh={zh} viewport={view.viewport}
        submitLabel={zh?"带到验收":"Review"} cancel={()=>setMarking(false)}
        submit={(scene,note)=>annotation.propose(p.serviceId+" · "+scene,note)} />}
      {status && <div className="preview-browser__status" role="status">{status}</div>}
    </div>
    {view && <small className="preview-browser__location" title={view.url}>{view.url}</small>}
  </div>;
}
