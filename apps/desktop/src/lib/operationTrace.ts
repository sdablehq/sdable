import { invoke as nativeInvoke } from "@tauri-apps/api/core";

type Phase = "received" | "rejected" | "refused" | "unconfirmed" | "ready" | "error" | "rejection" | "delay" | "bootError";
type Observation = { page: string; phase: Phase; link: string | null; durationUs: number; at: number; count: number };
const pending: Observation[] = [];
let page = "";
let timer: ReturnType<typeof setTimeout> | undefined;
let sending = false;
let dropped = 0;
const kinds = new Set(["get_startup_diagnostics", "read_host_diagnostics", "read_operation_trace", "record_page_trace", "reveal_operation_trace"]);

function schedule() {
  if (timer || sending || !pending.length) return;
  timer = setTimeout(flush, 120);
}

function flush() {
  clearTimeout(timer);
  timer = undefined;
  if (!pending.length || sending) return;
  sending = true;
  const events = pending.splice(0, 64);
  void nativeInvoke("record_page_trace", { events }).catch(() => {
    // A transport failure has unknown delivery. Never replay the command.
    dropped += events.length;
  }).finally(() => { sending = false; schedule(); });
}

function observe(phase: Phase, duration: number, link: string | null = null) {
  if (!page) return;
  const at = Date.now();
  const previous = pending[pending.length - 1];
  if (phase === "delay" && previous?.phase === phase && at - previous.at < 1000) {
    previous.count++;
    previous.durationUs = Math.max(previous.durationUs, Math.round(duration * 1000));
    return;
  }
  if (pending.length >= 128) {
    pending.shift();
    dropped++;
  }
  pending.push({ page, phase, link, at, durationUs: Math.round(duration * 1000), count: 1 });
  schedule();
}

export function startOperation(command: string) {
  if (!page || kinds.has(command)) return null;
  try {
    const link = crypto.randomUUID();
    const start = performance.now();
    return {
      headers: { "x-sdable-request": link },
      finish: (phase: Phase) => observe(phase, performance.now() - start, link),
    };
  } catch { return null; }
}

export function pageLoss() { return dropped; }

export function installPageTrace() {
  if (!("__TAURI_INTERNALS__" in window) || !crypto.randomUUID) return;
  page = crypto.randomUUID();
  const error = () => observe("error", 0);
  const rejection = () => observe("rejection", 0);
  const reset = () => { last = performance.now(); };
  let last = performance.now();
  const interval = setInterval(() => {
    const lag = performance.now() - last - 1000;
    if (!document.hidden && lag > 2000) observe("delay", lag);
    reset();
  }, 1000);
  window.addEventListener("error", error);
  window.addEventListener("unhandledrejection", rejection);
  document.addEventListener("visibilitychange", reset);
  window.addEventListener("pagehide", flush);
  return () => {
    clearInterval(interval);
    window.removeEventListener("error", error);
    window.removeEventListener("unhandledrejection", rejection);
    document.removeEventListener("visibilitychange", reset);
    window.removeEventListener("pagehide", flush);
    flush();
  };
}

export async function loadWorkspace<T>(load: () => Promise<T>, zh: boolean): Promise<T> {
  const start = performance.now();
  try {
    const app = await load();
    observe("ready", performance.now() - start);
    return app;
  } catch (error) {
    observe("bootError", performance.now() - start);
    const root = document.getElementById("root");
    if (root) {
      const title = document.createElement("h2");
      title.textContent = zh ? "工作区未能加载" : "Workspace could not load";
      const text = document.createElement("textarea");
      text.readOnly = true;
      text.rows = 6;
      text.cols = 40;
      text.value = JSON.stringify({ phase: "loadWorkspace", page, time: new Date().toISOString(), platform: navigator.platform }, null, 2);
      const button = document.createElement("button");
      button.textContent = zh ? "复制诊断" : "Copy diagnostics";
      button.onclick = async () => {
        text.select();
        try {
          await navigator.clipboard.writeText(text.value);
          button.textContent = zh ? "已复制" : "Copied";
        } catch { button.textContent = zh ? "复制失败，重试或手动复制" : "Copy failed. Retry or copy manually"; }
      };
      root.replaceChildren(title, text, button);
    }
    throw error;
  }
}
