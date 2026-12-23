import { useEffect, useRef, useState, type ButtonHTMLAttributes, type RefObject, type PropsWithChildren } from "react";
import { createPortal } from "react-dom";
import { CloseIcon } from "./icons";
import { IconButton } from "./IconButton";
import { PopupContainer, usePopupContainer } from "./PopupContainer";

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
  const popupHost = useRef<HTMLDivElement>(null);
  const modal = forceModal || onClose !== undefined;
  const { container } = usePopupContainer();
  const [parentHost, setParentHost] = useState<HTMLDivElement | null>(null);
  useEffect(() => {
    // A nested presentation layer cannot escape a modal ancestor. Wait for
    // sibling refs to attach even when the two layers mount together.
    if (!modal && container) setParentHost(container.current);
  }, [modal, container]);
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
  // Menus belong to the nearest dialog, outside its scrolling card. A portal
  // on document.body would be inert while showModal() owns the top layer.
  const content = <PopupContainer.Provider value={popupHost}>
    {children}
    <div ref={popupHost} className="dialog-layer__popups" />
  </PopupContainer.Provider>;
  if (modal) return createPortal(<dialog ref={dialog} className={`dialog-layer dialog-layer--modal ${className}`.trim()} role="dialog" aria-labelledby={labelledBy} aria-busy={busy}
    onCancel={event => { event.preventDefault(); event.stopPropagation(); onClose?.(); }}
    onClick={event => { if (dismissOnBackdrop && event.target === event.currentTarget) onClose?.(); }}>{content}</dialog>, document.body);
  const target = container ? parentHost : document.body;
  return target && createPortal(<div className={`dialog-layer ${className}`.trim()} role="presentation">{content}</div>, target);
}

export function DialogBody({ children }: PropsWithChildren) {
  return <div className="dialog-reading-body">{children}</div>;
}

type DialogCloseButtonProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> & {
  label: string;
};

export function DialogCloseButton({ label, className = "", ...props }: DialogCloseButtonProps) {
  return <IconButton purpose="assist" className={`dialog-close-button ${className}`.trim()} label={label} {...props}><CloseIcon size={15} aria-hidden="true" /></IconButton>;
}
