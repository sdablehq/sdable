import { ActionButton, type ActionButtonProps, type ActionPurpose } from "./ActionButton";

type IconButtonProps = Omit<ActionButtonProps, "busyLabel" | "purpose"> & {
  label: string;
  purpose: Extract<ActionPurpose, "entry" | "advance" | "assist" | "destructive">;
};

export function IconButton({ label, className = "", ...props }: IconButtonProps) {
  return <ActionButton type="button" className={`button-cmp--icon ${className}`.trim()}
    aria-label={label} title={label} {...props} />;
}
