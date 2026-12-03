import type { SessionMessagePart, SessionMessagePartStatus } from "../../../types/session";
import type { PlanWindowData } from "../activityParts";
import type { ActivityItemData } from "../activityParts";

export type PresentedPart = SessionMessagePart & { current?: boolean; parentToolName?: string | null };
export type PresentedGroup =
  | { kind: "part"; part: SessionMessagePart }
  | { kind: "planActivity"; part: SessionMessagePart; plan: PlanWindowData; items: PresentedPart[] }
  | {
    kind: "agentActivity"; id: string; items: PresentedPart[];
    status: SessionMessagePartStatus | "unknown";
    cover: PresentedPart | null;
    staticCover: PresentedPart | null;
    genericCover: PresentedPart | null;
    lastTool: PresentedPart | null;
    lastReasoning: PresentedPart | null;
    activeTool: PresentedPart | null;
    activeCount: number;
    runningCount: number;
    detailCount: number;
    coverActive: boolean;
  };

export function observedCover(items: ActivityItemData[]): ActivityItemData | null {
  const ordered = [...items].reverse();
  return ordered.find(item => item.current && item.status === "running")
    ?? ordered.find(item => item.kind === "toolCall" && item.status === "running" && item.activityKind !== "approvalReview")
    ?? items.at(-1) ?? null;
}
