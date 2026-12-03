import type { MouseEventHandler } from "react";
import { CheckIcon, CloseIcon } from "./icons";
import { ActionGroup } from "./ActionGroup";

type EditDecisionGroupProps = {
  confirmLabel: string;
  cancelLabel: string;
  onConfirm?: MouseEventHandler<HTMLButtonElement>;
  onCancel: MouseEventHandler<HTMLButtonElement>;
  confirmDisabled?: boolean;
  cancelDisabled?: boolean;
  busy?: boolean;
  confirmType?: "button" | "submit";
  className?: string;
};

export function EditDecisionGroup({
  confirmLabel,
  cancelLabel,
  onConfirm,
  onCancel,
  confirmDisabled = false,
  cancelDisabled = false,
  busy = false,
  confirmType = "button",
  className = "",
}: EditDecisionGroupProps) {
  return <ActionGroup className={`edit-decision-group ${className}`.trim()} aria-busy={busy || undefined}
    primary={<button
      type={confirmType}
      className="edit-decision-group__action edit-decision-group__action--confirm"
      aria-label={confirmLabel}
      title={confirmLabel}
      onClick={onConfirm}
      disabled={busy || confirmDisabled}
    ><CheckIcon size={16} aria-hidden="true" /></button>}
    secondary={<button
      type="button"
      className="edit-decision-group__action edit-decision-group__action--cancel"
      aria-label={cancelLabel}
      title={cancelLabel}
      onClick={onCancel}
      disabled={busy || cancelDisabled}
    ><CloseIcon size={16} aria-hidden="true" /></button>}
  />;
}
