import { ActionButton } from "../../components/ui/ActionButton";
import { CheckIcon } from "../../components/ui/icons";

export function SessionPlanEntryButton({ label, title, complete, disabled, describedBy, onOpen }: {
  label: string;
  title?: string | null | undefined;
  complete: boolean;
  disabled?: boolean;
  describedBy?: string | undefined;
  onOpen: () => void;
}) {
  return <ActionButton purpose="assist" onClick={onOpen} aria-haspopup="dialog" disabled={disabled}
    title={title ?? undefined} aria-label={title ? `${label} · ${title}` : undefined}
    aria-describedby={describedBy}>
    {label}
    {complete && <CheckIcon className="definition-plan-entry__done" aria-hidden="true" />}
  </ActionButton>;
}
