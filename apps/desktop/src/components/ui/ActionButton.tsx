import type { ComponentPropsWithRef, ReactNode } from "react";

export type ActionPurpose = "entry" | "advance" | "manage" | "assist" | "remove" | "destructive";

export type ActionButtonProps = Omit<ComponentPropsWithRef<"button">, "children"> & {
  purpose: ActionPurpose;
  busy?: boolean;
} & (
  { busyLabel: string; children: string } |
  { busyLabel?: never; children?: ReactNode }
);

export function ActionButton({ purpose, busy = false, busyLabel, children, className = "", disabled, "aria-busy": ariaBusy, ...props }: ActionButtonProps) {
  const alternateLabel = typeof children === "string" ? busyLabel : undefined;
  return (
    <button {...props}
      className={`button-cmp button-cmp--purpose-${purpose}${alternateLabel ? " button-cmp--reserve-label" : ""} ${className}`.trim()}
      disabled={busy || disabled} aria-busy={busy ? true : ariaBusy} data-action-busy={busy || undefined}>
      {alternateLabel ? <>
        <span className="button-cmp__reserved-label" aria-hidden="true">{children}</span>
        <span className="button-cmp__reserved-label" aria-hidden="true">{alternateLabel}</span>
        <span>{busy ? alternateLabel : children}</span>
      </> : children}
    </button>
  );
}
