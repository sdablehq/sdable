import type { SessionActivityKind, SessionMessagePart, SessionMessagePartStatus, SessionToolData } from "../../types/session";
import type { PresentedPart } from "./presentation/contract";
import { displayPartText } from "../../lib/sessionPartText.ts";
import { reasoningSummaryTitleOnly as titleOnlySummaryText } from "./reasoningSummaryPresentation.ts";
export { displayPartText } from "../../lib/sessionPartText.ts";
export { sdableToolResult } from "../../lib/agentToolResult.ts";
export { sdableMcpToolArguments, sdableMcpToolName } from "../../lib/sdableMcpTool.ts";

export const PLAN_ACTIVITY_NAME = "Sdable Plan Activity";

export type PlanWindowData = { entries: { content: string; status: string; priority: string }[]; toolCallIds: string[]; closed: boolean };

export function planWindow(part: SessionMessagePart): PlanWindowData | null {
  if (part.kind !== "plan" || !part.arguments) return null;
  try {
    const value = JSON.parse(part.arguments);
    return Array.isArray(value.entries) && value.entries.every((entry: unknown) => entry !== null && typeof entry === "object" && "content" in entry && typeof entry.content === "string" && "status" in entry && typeof entry.status === "string") && Array.isArray(value.toolCallIds) && value.toolCallIds.every((id: unknown) => typeof id === "string") && typeof value.closed === "boolean" ? value : null;
  } catch { return null; }
}

export const TOOL_ACTIVITY_NAME = "Sdable Tool Activity";

export const PARTIAL_PLAN_NAME = "Sdable Plan (unloaded)";

export type ActivityItemData = {
  readonly current: boolean;
  readonly activityKind: string | null;
  readonly id: string;
  readonly kind: "reasoning" | "toolCall";
  readonly text: string | null;
  readonly toolName: string | null;
  readonly toolData: SessionToolData | null;
  readonly parentToolName: string | null;
  readonly arguments: string | null;
  readonly result: string | null;
  readonly status: SessionMessagePartStatus;
  readonly ranges?: SessionMessagePart["displayRanges"];
  readonly displayRanges?: SessionMessagePart["displayRanges"];
  readonly presentationTextStart?: number;
};

export function activityRanges(item: Pick<ActivityItemData, "ranges" | "displayRanges">): SessionMessagePart["displayRanges"] | undefined {
  return item.ranges ?? item.displayRanges;
}

type ActivityVisibility = {
  kind: string;
  activityKind?: string | null;
  status: string;
  text?: unknown;
  arguments?: unknown;
  result?: unknown;
  toolData?: SessionToolData | null;
  current?: boolean;
  displayRanges?: SessionMessagePart["displayRanges"];
  ranges?: SessionMessagePart["displayRanges"];
};

export function internalActivityKind(item: { kind: string; activityKind?: string | null }): SessionActivityKind | null {
  if (item.kind === "reasoning") return isReasoningSummary(item) ? "reasoningSummary" : "thinking";
  return item.kind === "toolCall" && (item.activityKind === "approvalReview" || item.activityKind === "contextCompaction") ? item.activityKind : null;
}

type NativeReviewStatus = "inProgress" | "approved" | "denied" | "aborted" | "timedOut";
function reviewStatus(value: string | null): NativeReviewStatus | null {
  if (!value) return null;
  try {
    const data = JSON.parse(value);
    const status = data?.review?.status;
    return status === "inProgress" || status === "approved" || status === "denied" || status === "aborted" || status === "timedOut" ? status : null;
  } catch { return null; }
}

export function approvalReviewStatus(item: { kind: string; activityKind?: string | null; arguments: string | null; result: string | null }): NativeReviewStatus | null {
  if (item.kind !== "toolCall" || item.activityKind !== "approvalReview") return null;
  return reviewStatus(item.result) ?? reviewStatus(item.arguments);
}

export function isReasoningSummary(item: { kind: string; activityKind?: string | null }): boolean {
  return item.kind === "reasoning" && item.activityKind === "reasoningSummary";
}

export function activityIsCurrent(item: ActivityVisibility): boolean {
  return item.status === "running" && item.current !== false;
}

type ReasoningContent = {
  kind: string;
  activityKind?: string | null;
  status?: string;
  text?: unknown;
  ranges?: SessionMessagePart["displayRanges"];
  displayRanges?: SessionMessagePart["displayRanges"];
  presentationTextStart?: number;
};

export function reasoningSummaryTitleOnly(item: ReasoningContent): boolean {
  if (!isReasoningSummary(item) || item.status === "failed" || item.status === "incomplete"
    || item.presentationTextStart) return false;
  return !(item.ranges ?? item.displayRanges) && titleOnlySummaryText(displayPartText(item.text));
}

export function reasoningHasReadableContent(item: ReasoningContent): boolean {
  if (item.kind !== "reasoning") return false;
  if (reasoningSummaryTitleOnly(item)) return false;
  const ranges = item.ranges ?? item.displayRanges;
  return Boolean(displayPartText(item.text).trim() || ranges?.text);
}

export function activityHasDetail(item: Pick<ActivityVisibility, "kind" | "activityKind" | "text" | "arguments" | "result" | "toolData"> & { status?: string; ranges?: SessionMessagePart["displayRanges"]; displayRanges?: SessionMessagePart["displayRanges"] }): boolean {
  if (reasoningSummaryTitleOnly(item)) return false;
  const ranges = item.ranges ?? item.displayRanges;
  return item.status === "failed" || Boolean(displayPartText(item.text).trim() || displayPartText(item.arguments).trim()
    || displayPartText(item.result).trim() || item.toolData?.content?.length
    || item.toolData?.locations?.length || item.toolData?.contentTruncated || ranges?.toolData || ranges?.text);
}

export function reasoningActivityVisible(item: ActivityVisibility, current: boolean): boolean {
  if (reasoningSummaryTitleOnly(item)) return current && item.status === "running";
  return activityHasDetail(item);
}

export function activityIsVisible(item: ActivityVisibility): boolean {
  return item.kind !== "reasoning" || reasoningActivityVisible(item, item.current === true);
}

function optionalDisplayText(value: unknown): string | null {
  return value === undefined || value === null ? null : displayPartText(value);
}

export function serializeActivityItem(part: PresentedPart): ActivityItemData {
  return {
    current: part.current ?? part.status === "running",
    activityKind: part.activityKind ?? null,
    id: part.id,
    kind: part.kind === "reasoning" ? "reasoning" : "toolCall",
    text: part.kind === "reasoning" ? displayPartText(part.text) : null,
    toolName: optionalDisplayText(part.toolName),
    toolData: part.toolData ?? null,
    parentToolName: part.parentToolName ?? null,
    arguments: optionalDisplayText(part.arguments),
    result: optionalDisplayText(part.result),
    status: part.status,
    ...(part.displayRanges ? { ranges: part.displayRanges } : {}),
    ...(part.presentationTextStart ? { presentationTextStart: part.presentationTextStart } : {}),
  };
}
