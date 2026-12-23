import { ActionButton } from "../../components/ui/ActionButton";
import { CheckIcon, FlowchartIcon, TextIcon } from "../../components/ui/icons";

export function SessionPlanEntryButton({ kind, label, title, complete, disabled, describedBy, onOpen }: {
  kind: "proposal" | "initiative";
  label: string;
  title?: string | null | undefined;
  complete: boolean;
  disabled?: boolean;
  describedBy?: string | undefined;
  onOpen: () => void;
}) {
  const Icon = kind === "initiative" ? FlowchartIcon : TextIcon;
  return <ActionButton type="button" purpose="assist" onClick={onOpen} aria-haspopup="dialog" disabled={disabled}
    title={title ?? undefined} aria-label={title ? `${label} · ${title}` : undefined}
    aria-describedby={describedBy}>
    <Icon size={16} aria-hidden="true" /><span>{label}</span>
    {complete && <CheckIcon className="definition-plan-entry__done" aria-hidden="true" />}
  </ActionButton>;
}
