import { useEffect, useRef, type ButtonHTMLAttributes, type RefObject, type PropsWithChildren } from "react";
import { createPortal } from "react-dom";
import { CloseIcon } from "./icons";
import { IconButton } from "./IconButton";

type DialogProps = PropsWithChildren<{
  className?: string;
  onClose?: () => void;
  labelledBy?: string;
  busy?: boolean;
  initialFocus?: RefObject<HTMLElement | null>;
  forceModal?: boolean;
  dismissOnBackdrop?: boolean;
}>;

export function Dialog({ className = "", children, onClose, labelledBy, busy, initialFocus, forceModal = false, dismissOnBackdrop = true }: DialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const modal = forceModal || onClose !== undefined;
  useEffect(() => {
    if (!modal) return;
    const element = dialog.current;
    const trigger = document.activeElement;
    element?.showModal();
    initialFocus?.current?.focus({ preventScroll: true });
    return () => {
      element?.close();
      if (trigger instanceof HTMLElement && trigger.isConnected && trigger.getClientRects().length) trigger.focus({ preventScroll: true });
    };
  }, [modal, initialFocus]);
  if (modal) return createPortal(<dialog ref={dialog} className={`dialog-layer dialog-layer--modal ${className}`.trim()} role="dialog" aria-labelledby={labelledBy} aria-busy={busy}
    onCancel={event => { event.preventDefault(); onClose?.(); }}
    onClick={event => { if (dismissOnBackdrop && event.target === event.currentTarget) onClose?.(); }}>{children}</dialog>, document.body);
  return createPortal(<div className={`dialog-layer ${className}`.trim()} role="presentation">{children}</div>, document.body);
}

type DialogCloseButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> & {
  label: string;
};

export function DialogCloseButton({ label, className = "", ...props }: DialogCloseButtonProps) {
  return <IconButton purpose="assist" className={`dialog-close-button ${className}`.trim()} label={label} {...props}><CloseIcon size={15} aria-hidden="true" /></IconButton>;
}
