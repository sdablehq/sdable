import { createContext, useContext, useState, type PropsWithChildren } from "react";
import { Tooltip } from "@base-ui/react/tooltip";
import { usePopupContainer } from "../ui/PopupContainer";
import type { AgentTrigger, IntentProjection, IntentSelectionInput } from "../../types/agentIntent";
import { selectionForTrigger } from "../../types/agentIntent";
import type { Locale } from "../../i18n/locales";
import type { AgentMetadataCache } from "../../types/session";
import "../../styles/agent-intent-preview.scss";

export const AgentIntentPreviewContext = createContext<{ projection: IntentProjection | null; locale: Locale; metadata?: AgentMetadataCache } | null>(null);

export function AgentIntentPreview({ trigger, boundSelection, children }: PropsWithChildren<{ trigger: AgentTrigger; boundSelection?: IntentSelectionInput | undefined }>) {
  const context = useContext(AgentIntentPreviewContext);
  const popup = usePopupContainer();
  const [open, setOpen] = useState(false);
  if (!context) return children;
  const { projection, locale } = context;
  const intent = projection?.triggerIntents[trigger];
  const selection = boundSelection ?? selectionForTrigger(projection, trigger);
  const unknown = locale === "zh-CN" ? "待检测" : "Not checked";
  const blocked = locale === "zh-CN" ? "无法启动，请检查 Agent运行时配置" : "Cannot start; check Agent runtime configuration";
  const previewLabel = locale === "zh-CN" ? "查看本次 Agent 配置" : "Preview Agent configuration";
  const statuses = intent && projection?.configuration.intents[intent]?.selection
    ? [projection.intentStatuses[intent]] : projection?.defaultStatuses;
  const pending = statuses?.some(status => status?.state === "checking" || status?.state === "unknown");
  const supportsSpeed = selection && context.metadata?.entries[selection.agent]?.models.find(model => model.id === selection.model)?.supportedServiceTiers.length;
  const speed = selection?.serviceTier === "fast" ? (locale === "zh-CN" ? "快速" : "Fast")
    : selection?.serviceTier ?? (supportsSpeed ? (locale === "zh-CN" ? "标准" : "Standard") : null);
  const description = selection
    ? [selection.agent, selection.model, selection.reasoningEffort, speed].filter(Boolean).join(" · ")
    : projection && !pending ? blocked : unknown;
  return <Tooltip.Root open={open} onOpenChange={setOpen}>
    <Tooltip.Trigger delay={200} tabIndex={-1} render={<span className="agent-intent-preview" aria-label={description}>{children}<button type="button" className="agent-intent-preview__touch" aria-label={previewLabel} onClick={event => { event.stopPropagation(); setOpen(value => !value); }}>ⓘ</button></span>} />
    <Tooltip.Portal {...popup}><Tooltip.Positioner className="tooltip-icon__positioner" side="top" sideOffset={7} positionMethod="fixed" collisionPadding={8}><Tooltip.Popup className="tooltip-icon__popup">{description}</Tooltip.Popup></Tooltip.Positioner></Tooltip.Portal>
  </Tooltip.Root>;
}
