import type { SessionMessagePart } from "../../../types/session";
import { approvalReviewStatus, displayPartText } from "../activityParts.ts";
import type { PresentedPart } from "./contract";

const hasBoundary = (part: SessionMessagePart) =>
  part.activityKind === "contextCompaction" || approvalReviewStatus(part) === "denied";

const isActivity = (part: SessionMessagePart) =>
  part.kind === "reasoning" || part.kind === "toolCall";

export function joinsActivity(previous: PresentedPart, next: SessionMessagePart): boolean {
  return isActivity(previous) && isActivity(next) && !hasBoundary(previous) && !hasBoundary(next);
}

export function isActiveSideEffect(part: Pick<SessionMessagePart, "kind" | "status" | "activityKind"> | null | undefined): boolean {
  return part?.kind === "toolCall" && part.status === "running" && part.activityKind !== "approvalReview";
}

export function latestActiveSideEffect<T extends Pick<SessionMessagePart, "kind" | "status" | "activityKind">>(items: readonly T[]): T | null {
  for (let index = items.length - 1; index >= 0; index--) {
    const item = items[index]!;
    if (isActiveSideEffect(item)) return item;
  }
  return null;
}

export function activityCover(lastTool: PresentedPart | null, lastReasoning: PresentedPart | null,
  genericCover: PresentedPart | null, activeTool: PresentedPart | null = null): PresentedPart | null {
  if (genericCover?.current && genericCover.kind === "reasoning") return genericCover;
  return activeTool ?? lastTool ?? lastReasoning ?? genericCover;
}

export function activityStaticCover(lastTool: PresentedPart | null, lastReasoning: PresentedPart | null,
  genericCover: PresentedPart | null): PresentedPart | null {
  return lastTool ?? lastReasoning ?? genericCover;
}

export function coverAnimates(cover: PresentedPart | null): boolean {
  return Boolean(cover && cover.status === "running" && cover.activityKind !== "approvalReview");
}

export function parentActivityTitle(part: SessionMessagePart,
  byId: ReadonlyMap<string, SessionMessagePart>): string | null {
  const parentId = part.toolData?.parentToolCallId;
  if (!parentId || parentId === part.id) return null;
  const parent = byId.get(parentId);
  if (parent?.kind !== "toolCall") return null;
  const seen = new Set([part.id]);
  let cursor: SessionMessagePart | undefined = parent;
  while (cursor) {
    if (seen.has(cursor.id)) return null;
    seen.add(cursor.id);
    cursor = byId.get(cursor.toolData?.parentToolCallId ?? "");
  }
  return parent.toolName ? displayPartText(parent.toolName) : parent.toolData?.name || parent.id;
}
