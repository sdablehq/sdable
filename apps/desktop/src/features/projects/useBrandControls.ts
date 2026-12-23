import { useLayoutEffect, useRef } from "react";
import { emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { isDesktopShellAvailable } from "../../lib/desktop";

// AppKit keeps tracking across the native buttons, even when the webview
// loses hover. Keep the background and its transition in the sidebar.
export function useBrandControls() {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const mark = ref.current;
    if (!mark?.closest(".app-shell--macos-titlebar") || !isDesktopShellAvailable()) return;
    let disposed = false;
    let unlisten: UnlistenFn | undefined;
    const fallback = () => {
      if (!disposed) mark.closest(".desk-brand")?.setAttribute("data-native-fallback", "");
    };
    const send = (width: number, height: number) => {
      void emitTo("main", "sdable-project-brand", [width, height]).catch(fallback);
    };
    const measure = () => send(mark.offsetWidth, mark.offsetHeight);
    const reset = () => {
      mark.removeAttribute("data-controls-visible");
      send(0, 0);
    };
    const observer = new ResizeObserver(measure);
    // Subscribe before the first measurement: the pointer may already be here.
    void listen<boolean>("sdable-brand-controls-visible", ({ payload }) => {
      if (!disposed) mark.toggleAttribute("data-controls-visible", payload);
    }, { target: "main" }).then((stop) => {
      if (disposed) return stop();
      unlisten = stop;
      observer.observe(mark);
      window.addEventListener("pagehide", reset);
      window.addEventListener("pageshow", measure);
    }).catch(fallback);
    return () => {
      disposed = true;
      observer.disconnect();
      window.removeEventListener("pagehide", reset);
      window.removeEventListener("pageshow", measure);
      if (unlisten) {
        unlisten();
        reset();
      }
    };
  }, []);
  return ref;
}
