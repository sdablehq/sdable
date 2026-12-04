import { useLayoutEffect, useState, type ReactNode } from "react";
import { Toast } from "@base-ui/react/toast";

function activeModal(): HTMLDialogElement | null {
  const focused = document.activeElement?.closest<HTMLDialogElement>("dialog:modal");
  if (focused) return focused;
  const modals = document.querySelectorAll<HTMLDialogElement>("dialog:modal");
  return modals[modals.length - 1] ?? null;
}

export function ErrorNotificationPortal({ children, label }: { children: ReactNode; label: string }) {
  const [container, setContainer] = useState<HTMLElement | null>(null);
  useLayoutEffect(() => {
    const sync = () => setContainer(activeModal() ?? document.body);
    sync();
    const observer = new MutationObserver(sync);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["open"] });
    document.addEventListener("focusin", sync);
    return () => { observer.disconnect(); document.removeEventListener("focusin", sync); };
  }, []);
  return container && <Toast.Portal container={container} className="error-notifications-portal">
    <Toast.Viewport className="error-notifications" aria-label={label}>{children}</Toast.Viewport>
  </Toast.Portal>;
}
