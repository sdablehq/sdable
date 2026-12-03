import type { Translation } from "../../i18n/locales";
import type { ActivityTypeIconKind } from "./ActivityTypeIcon";
import { activityIsCurrent, internalActivityKind, reasoningSummaryTitleOnly, sdableMcpToolName, type ActivityItemData } from "./activityParts.ts";
import { observedCover } from "./presentation/contract.ts";
import { reasoningFirstSentence, reasoningSummaryTitle } from "./reasoningSummaryPresentation.ts";

export type ActivityPresentationCopy = Pick<Translation,
  "agentActivityProcess" | "agentActivityThinking" | "agentActivityReasoningRecord" | "agentActivityApprovalReview" |
  "agentActivityCompactionRunning" | "agentActivityCompactionOrganizing" | "agentActivityCompactionComplete" | "agentActivityCompaction" |
  "agentActivitySdableTool" | "agentActivityReadFiles" | "agentActivityRanCommand" |
  "agentActivityChangedFiles" | "agentActivitySearchedWeb" | "agentActivityViewedImage" |
  "agentActivityGeneratedImage" | "agentActivityUsedTool" | "agentActivityUsedIntegration">;

function parseArguments(value: unknown): Record<string, unknown> {
  if (value && typeof value === "object" && !Array.isArray(value)) return value as Record<string, unknown>;
  if (typeof value !== "string" || !value) return {};
  try {
    const parsed = JSON.parse(value);
    return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? parsed : {};
  } catch {
    return {};
  }
}

export function activityPresentation(item: ActivityItemData, copy: ActivityPresentationCopy): { icon: ActivityTypeIconKind | null; label: string } {
  const internal = internalActivityKind(item);
  if (internal === "contextCompaction") return { icon: "compact", label: activityIsCurrent(item)
    ? copy.agentActivityCompactionRunning
    : item.status === "complete" ? copy.agentActivityCompactionComplete : copy.agentActivityCompaction };
  if (internal === "thinking" || internal === "reasoningSummary") {
    const text = item.text ?? "";
    if (reasoningSummaryTitleOnly(item) && activityIsCurrent(item)) return { icon: null, label: copy.agentActivityThinking };
    return { icon: null, label: (item.presentationTextStart ? null : reasoningSummaryTitle(text, activityIsCurrent(item)))
      ?? reasoningFirstSentence(text) ?? copy.agentActivityThinking };
  }
  if (internal === "approvalReview") return { icon: "shield", label: copy.agentActivityApprovalReview };
  const sdableTool = sdableMcpToolName(item);
  if (sdableTool) return { icon: "tool", label: copy.agentActivitySdableTool(sdableTool, item.arguments) };
  const input = parseArguments(item.arguments);
  const server = typeof input.server === "string" ? input.server.trim() : "";
  const tool = typeof input.tool === "string" ? input.tool.trim() : "";
  if (server && tool && /^[\w.-]{1,64}$/.test(server)) {
    return { icon: "tool", label: copy.agentActivityUsedIntegration(server.toLowerCase() === "context7" ? "Context7" : server) };
  }
  switch (item.toolData?.kind) {
    case "read": return { icon: "read", label: copy.agentActivityReadFiles };
    case "execute": return { icon: "command", label: copy.agentActivityRanCommand };
    case "edit": case "delete": case "move": return { icon: "change", label: copy.agentActivityChangedFiles };
    case "search": case "fetch": return { icon: "search", label: copy.agentActivitySearchedWeb };
    default: return { icon: "tool", label: copy.agentActivityUsedTool(item.toolData?.name ?? item.toolName ?? "Tool") };
  }
}

export function activityTitle(item: ActivityItemData, fallback: string): string {
  if (item.activityKind === "contextCompaction" || item.activityKind === "approvalReview") return fallback;
  if (item.kind === "reasoning") return fallback;
  if (item.kind === "toolCall" && !sdableMcpToolName(item)) return item.toolName ?? item.toolData?.name ?? fallback;
  return fallback;
}

export function activitySummaryPresentation(items: ActivityItemData[], copy: ActivityPresentationCopy, groupStatus?: ActivityItemData["status"] | "unknown") {
  const tools = items.filter(item => item.kind === "toolCall");
  const current = observedCover(items);
  const item = current && (current.kind === "reasoning"
    ? activityIsCurrent(current)
    : current.status === "running" && current.activityKind !== "approvalReview")
    ? current
    : tools.at(-1) ?? current;
  if (!item) return null;
  return activityCoverSummary(item, items.some(candidate => activityIsCurrent(candidate) && candidate.activityKind !== "approvalReview"),
    copy, groupStatus);
}

export function activityCoverSummary(item: ActivityItemData | null, active: boolean,
  copy: ActivityPresentationCopy, groupStatus?: ActivityItemData["status"] | "unknown") {
  if (!item) return null;
  const presentation = activityPresentation(item, copy);
  return {
    id: item.id,
    kind: item.kind,
    status: groupStatus ?? item.status,
    internal: Boolean(internalActivityKind(item)),
    active,
    icon: presentation.icon,
    label: activityTitle(item, presentation.label),
  };
}
