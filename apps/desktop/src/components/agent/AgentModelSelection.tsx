import { usePopupContainer } from "../ui/PopupContainer";
import { useEffect, useRef } from "react";
import { AgentModelStatus } from "./AgentModelStatus";
import { agentModelAdmission } from "./agentSendAdmission";
import { Menu } from "@base-ui/react/menu";
import { CheckIcon, ChevronDownIcon, FlashIcon, FlashFilledIcon } from "../ui/icons";
import type { AgentInitializationState, AgentModelDiscovery, AgentModelOption } from "../../types/session";
import { ModelSelector, type ModelSelectorOption } from "../assistant-ui/ModelSelector";
import { AgentIcon } from "./AgentIcon";
import { TooltipIcon } from "../ui/TooltipIcon";
import { agentModelLabel, agentModelProviderId } from "./agentModelProvider";

export type AgentModelSelectionValue = { model: string; reasoningEffort: string | null; serviceTier: string | null; readOnly?: boolean };
export type AgentSelectionOption = { id: string; name: string; description?: string };

export { resolveAgentModelSelection } from "./resolveAgentModelSelection";
import { resolveAgentModelSelection } from "./resolveAgentModelSelection";

type AgentSelectionProps = { agents: AgentSelectionOption[]; agent: string; label: string; disabled?: boolean; readOnly?: boolean; allowEmpty?: boolean; showIcons?: boolean; onChange: (agent: string) => void };

export function AgentSelection({ agents, agent, label, disabled = false, readOnly = false, allowEmpty = false, showIcons = true, onChange }: AgentSelectionProps) {
  const options: ModelSelectorOption[] = agents.map((option) => ({ ...option, disabled: readOnly, icon: showIcons && option.id ? <AgentIcon agent={option.id} /> : null }));
  if (!allowEmpty && !options.some((option) => option.id === agent)) return null;
  return <div className="agent-selection">
    <ModelSelector.Root models={options} value={agent} {...(readOnly ? {} : { onValueChange: onChange })}>
      <ModelSelector.Trigger aria-label={label} title={agents.find(option => option.id === agent)?.name ?? label} disabled={disabled}><ModelSelector.Value placeholder={agent || label} /></ModelSelector.Trigger>
      <ModelSelector.Content label={label} />
    </ModelSelector.Root>
  </div>;
}

type AgentModelSelectionProps = {
  models: AgentModelOption[] | undefined;
  model: string;
  reasoningEffort: string | null | undefined;
  serviceTier?: string | null;
  modelLabel: string;
  reasoningEffortLabel: string;
  speedLabel: string;
  standardSpeedLabel: string;
  fastSpeedLabel: string;
  disabled?: boolean;
  readOnly?: boolean;
  loading?: boolean;
  initializationState?: AgentInitializationState | undefined;
  discovery?: AgentModelDiscovery | undefined;
  loadingLabel?: string | undefined;
  failureLabel?: string | undefined;
  authenticationLabel?: string | undefined;
  retryLabel?: string | undefined;
  onRetry?: (() => void) | undefined;
  warning?: string | null | undefined;
  preserveEmpty?: boolean;
  onDemand?: boolean | undefined;
  onOpen?: (() => void) | undefined;
  onChooseModel?: ((model: string) => void) | undefined;
  variant: "composer";
  onChange: (selection: AgentModelSelectionValue) => void;
};

export function AgentModelSelection({ models, model, reasoningEffort, serviceTier = null, modelLabel, reasoningEffortLabel, speedLabel, standardSpeedLabel, fastSpeedLabel, disabled = false, readOnly = false, loading = false, initializationState, discovery, loadingLabel = modelLabel, failureLabel = modelLabel, authenticationLabel, retryLabel, onRetry, warning = null, preserveEmpty = false, onDemand = false, onOpen, onChooseModel, variant, onChange }: AgentModelSelectionProps) {
  const popup = usePopupContainer();
  const selection = resolveAgentModelSelection(models, model, reasoningEffort, serviceTier, preserveEmpty);
  const visibleModels = models ?? [];
  const reasoningArrivals = useRef(new Set<string>());
  useEffect(() => {
    const selected = selection.selectedModel;
    if (readOnly || preserveEmpty || !selected || selected.supportedReasoningEfforts.length === 0) return;
    if (reasoningEffort || reasoningArrivals.current.has(selected.id)) return;
    reasoningArrivals.current.add(selected.id);
    const next = resolveAgentModelSelection(visibleModels, selection.model, null, serviceTier, false);
    if (next.reasoningEffort) onChange({ model: next.model, reasoningEffort: next.reasoningEffort, serviceTier: next.serviceTier });
  }, [selection.selectedModel, selection.model, reasoningEffort, serviceTier, preserveEmpty, readOnly, visibleModels, onChange]);
  if (!agentModelAdmission(initializationState, discovery, onDemand) && initializationState !== "unconfigured") return <AgentModelStatus initializationState={initializationState} discovery={discovery} loadingLabel={loadingLabel} failureLabel={failureLabel} authenticationLabel={authenticationLabel} retryLabel={retryLabel} onRetry={onRetry} />;
  if ((loading || !models) && !onDemand) return <span className={`agent-model-selection__loading agent-model-selection__loading--${variant}`} aria-label={modelLabel}>{warning && <TooltipIcon label={warning} tone="warning" />}</span>;
  const discoveryPending = onDemand && (!discovery || discovery.state === "pending" || discovery.state === "loading");
  const isLoading = loading || (onDemand && visibleModels.length === 0 && discoveryPending);
  const modelName = selection.selectedModel?.name ?? (model || modelLabel);
  const modelProvider = selection.selectedModel ? agentModelProviderId(selection.selectedModel) : null;
  const modelValue = selection.selectedModel ? agentModelLabel(selection.selectedModel) : "";
  const SpeedIcon = selection.serviceTier === "fast" ? FlashFilledIcon : FlashIcon;
  const speedValue = selection.serviceTier === "" ? "" : selection.serviceTier === "fast" ? fastSpeedLabel : selection.serviceTier ?? standardSpeedLabel;
  const speedDescription = `${speedLabel}: ${speedValue || speedLabel}`;
  return <div className={`agent-model-selection agent-model-selection--${variant}`} data-read-only={readOnly || undefined} aria-readonly={readOnly || undefined} data-reasoning={selection.supportsReasoningEffort ? "supported" : "unsupported"} data-speed={selection.supportsServiceTier ? "supported" : "unsupported"} data-model-provider={visibleModels.some(option => agentModelProviderId(option)) ? "shown" : undefined}>
    <Menu.Root modal={false} onOpenChange={(open) => { if (open && !readOnly && onDemand) onOpen?.(); }}>
      <Menu.Trigger className="agent-model-selection__trigger" title={[modelName, modelProvider, selection.reasoningEffort].filter(Boolean).join(" · ")} aria-label={modelProvider ? `${modelLabel}: ${modelName} · ${modelProvider}` : modelLabel} disabled={readOnly || disabled || (!onDemand && visibleModels.length === 0)}>
        <span className="agent-model-selection__value">
          {selection.supportsServiceTier && selection.serviceTier !== "" && <span className="agent-model-selection__speed" title={speedDescription}><SpeedIcon size={14} role="img" aria-label={speedDescription} /></span>}
          <span className="agent-model-selection__model-line">
            <span className="agent-model-selection__model">{onDemand && isLoading && !model ? loadingLabel : modelName}</span>
            {modelProvider && <span className="agent-model-selection__provider"> · {modelProvider}</span>}
            {selection.supportsReasoningEffort && selection.reasoningEffort && <span className="agent-model-selection__reasoning"> · {selection.reasoningEffort}</span>}
          </span>
        </span>
        <ChevronDownIcon size={13} aria-hidden="true" />
      </Menu.Trigger>
      <Menu.Portal {...popup}>
        <Menu.Positioner className="agent-model-selection__positioner" side="top" align="end" sideOffset={6} collisionPadding={8}>
          <Menu.Popup className="agent-model-selection__popover">
            {onDemand && visibleModels.length === 0 && <Menu.Item disabled className="agent-model-selection__option"><span className="agent-model-selection__option-label"><span>{isLoading ? loadingLabel : failureLabel}</span></span></Menu.Item>}
            <CapabilityMenu label={modelLabel} value={modelValue} selected={selection.model} options={visibleModels.map(option => ({ id: option.id, label: option.name, provider: agentModelProviderId(option) }))} onSelect={(nextModel) => {
              const next = resolveAgentModelSelection(visibleModels, nextModel, null, preserveEmpty ? "" : null, preserveEmpty);
              if (onDemand) onChooseModel?.(next.model);
              onChange({ model: next.model, reasoningEffort: next.reasoningEffort, serviceTier: preserveEmpty && !next.supportsServiceTier ? null : next.serviceTier });
            }} />
            {selection.supportsReasoningEffort && <CapabilityMenu label={reasoningEffortLabel} value={selection.reasoningEffort ?? ""} selected={selection.reasoningEffort} options={selection.reasoningEfforts.map((effort) => ({ id: effort, label: effort }))} onSelect={(nextEffort) => onChange({ model: selection.model, reasoningEffort: nextEffort, serviceTier: selection.serviceTier })} />}
            {selection.supportsServiceTier && <CapabilityMenu label={speedLabel} value={speedValue} selected={selection.serviceTier === "" ? null : selection.serviceTier ?? ""} options={[{ id: "", label: standardSpeedLabel }, ...selection.serviceTiers.map((tier) => ({ id: tier, label: tier === "fast" ? fastSpeedLabel : tier }))]} onSelect={(nextTier) => onChange({ model: selection.model, reasoningEffort: selection.reasoningEffort, serviceTier: nextTier || null })} />}
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
    {warning && <TooltipIcon label={warning} tone="warning" />}
  </div>;
}

function CapabilityMenu({ label, value, selected, options, onSelect }: { label: string; value: string; selected: string | null; options: { id: string; label: string; provider?: string | null }[]; onSelect: (value: string) => void }) {
  const popup = usePopupContainer();
  return <Menu.SubmenuRoot>
    <Menu.SubmenuTrigger className="agent-model-selection__row" openOnHover delay={70} closeDelay={120}>
      <span>{label}</span><strong className="agent-model-selection__row-value">{value}</strong><ChevronDownIcon size={13} aria-hidden="true" />
    </Menu.SubmenuTrigger>
    <Menu.Portal {...popup}>
      <Menu.Positioner className="agent-model-selection__positioner" side="right" align="start" sideOffset={4} collisionPadding={8}>
        <Menu.Popup className="agent-model-selection__submenu" aria-label={label}>
          {options.map((option) => <Menu.Item closeOnClick={false} className={`agent-model-selection__option${selected === option.id ? " is-selected" : ""}`} key={option.id || "default"} onClick={() => onSelect(option.id)}>
            <span className="agent-model-selection__option-label"><span>{option.label}</span>{option.provider && <span className="agent-model-selection__provider"> · {option.provider}</span>}</span>{selected === option.id && <CheckIcon size={14} aria-hidden="true" />}
          </Menu.Item>)}
        </Menu.Popup>
      </Menu.Positioner>
    </Menu.Portal>
  </Menu.SubmenuRoot>;
}
