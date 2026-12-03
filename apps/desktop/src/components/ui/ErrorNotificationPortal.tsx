import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Toast } from "@base-ui/react/toast";

export function ErrorNotificationPortal({ children, visible, label }: { children: ReactNode; visible: boolean; label: string }) {
  const [container, setContainer] = useState<HTMLElement | null>(null);
  const viewport = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const sync = () => setContainer(document.activeElement?.closest<HTMLDialogElement>("dialog:modal")
      ?? document.querySelector<HTMLDialogElement>("dialog:modal") ?? document.body);
    sync();
    const observer = new MutationObserver(sync);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["open"] });
    document.addEventListener("focusin", sync);
    return () => { observer.disconnect(); document.removeEventListener("focusin", sync); };
  }, []);
  useLayoutEffect(() => {
    const element = viewport.current;
    if (!element?.isConnected) return;
    if (visible && !element.matches(":popover-open")) element.showPopover();
    else if (!visible && element.matches(":popover-open")) element.hidePopover();
  }, [visible, container]);
  return container && <Toast.Portal container={container}>
    <Toast.Viewport ref={element => {
      viewport.current = element;
      if (element?.isConnected && visible && !element.matches(":popover-open")) element.showPopover();
    }} popover="manual" className="error-notifications" aria-label={label}>{children}</Toast.Viewport>
  </Toast.Portal>;
}
