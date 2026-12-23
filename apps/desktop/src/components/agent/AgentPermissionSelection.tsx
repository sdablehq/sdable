import { ModelSelector } from "../assistant-ui/ModelSelector";
import type { AgentPermissionMode } from "../../types/session";

type AgentPermissionSelectionProps = {
  value: AgentPermissionMode | null;
  supportedModes: readonly AgentPermissionMode[];
  label: string;
  requestApprovalLabel: string;
  approveForMeLabel: string;
  fullAccessLabel: string;
  disabled?: boolean;
  onChange: (value: AgentPermissionMode) => void;
};

export function AgentPermissionSelection({ value, supportedModes, label, requestApprovalLabel, approveForMeLabel, fullAccessLabel, disabled = false, onChange }: AgentPermissionSelectionProps) {
  if (supportedModes.length === 0) return null;
  const labels: Record<AgentPermissionMode, string> = {
    requestApproval: requestApprovalLabel,
    approveForMe: approveForMeLabel,
    fullAccess: fullAccessLabel,
  };
  const options = supportedModes.map((id) => ({ id, name: labels[id] }));
  return <div className="agent-permission-selection" data-mode={value}>
    <ModelSelector.Root models={options} value={value ?? ""} onValueChange={(mode) => onChange(mode as AgentPermissionMode)}>
      <ModelSelector.Trigger aria-label={label} title={value ? labels[value] : label} disabled={disabled}><ModelSelector.Value placeholder={label} /></ModelSelector.Trigger>
      <ModelSelector.Content label={label} align="end" />
    </ModelSelector.Root>
  </div>;
}
