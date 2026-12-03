import type { ActionActor, ActionDomain, ActionKey, ActionStatus, ActionStepStatus } from "./action.ts";

export interface HistoryCursor { projectId: string; changeId: string; historyVersion: number; afterSequence: number }

export interface HistorySource {
  kind: string;
  executionId?: string;
  revision?: number;
  commandId?: string | null;
  attemptId?: string;
  evidenceId?: string;
  candidateId?: string;
  receiptId?: string;
  requestKey?: string;
}

export interface HistorySummary {
  eventId: string;
  projectId: string;
  changeId: string;
  sequence: number;
  kind: string;
  schemaVersion: number;
  source: HistorySource;
  occurredAtMs: number | null;
  recordedAtMs: number;
}

export interface HistoryEvent extends HistorySummary {
  historyVersion: number;
  data: { kind: string; [key: string]: unknown };
  applicability: "current" | "historical" | "unknown" | "notApplicable";
}

export type HistoryDisplay = "main" | "detail" | "hidden";
export type HistoryTimeKind = "instant" | "longRunning";
export type HistoryLane = "system" | "human" | "neutral";
export type HistoryResult = "none" | "succeeded" | "failed" | "cancelled" | "needsInput" | "unknown";

export interface HistoryLocalizedText {
  zhCN: string;
  enUS: string;
}

export type HistoryGroup =
  | { kind: "attempt"; attemptId: string }
  | { kind: "effect"; receiptId: string }
  | { kind: "accept"; commandId: string }
  | { kind: "cleanup"; requestKey: string };

export type HistoryNodeContent =
  | {
    kind: "action";
    executionId: string;
    key: ActionKey;
    domain: ActionDomain;
    status: ActionStatus | null;
    supersedesExecutionId: string | null;
  }
  | { kind: "event"; eventKind: string }
  | { kind: "process"; group: HistoryGroup };

export interface HistoryStepLine {
  id: string;
  key: string;
  status: ActionStepStatus;
  timeKind: HistoryTimeKind;
  endRecorded: boolean;
  endAtMs: number | null;
  durationMs: number | null;
  anchorEventId: string;
  firstSequence: number;
  fragment: boolean;
}

export interface HistoryTimelineNode {
  id: string;
  anchorEventId: string;
  firstSequence: number;
  orderSequence: number;
  orderSlot: number;
  display: HistoryDisplay;
  lane: HistoryLane;
  actor: ActionActor | null;
  timeKind: HistoryTimeKind;
  endRecorded: boolean;
  endAtMs: number | null;
  durationMs: number | null;
  result: HistoryResult;
  fragment: boolean;
  memberCount: number;
  stepCount: number;
  summariesTruncated: boolean;
  title: HistoryLocalizedText;
  summaries: HistoryLocalizedText[];

  content: HistoryNodeContent;
}

export interface HistoryReadMetadata {
  projectId: string;
  changeId: string;
  historyVersion: number;
  completeFromSequence: number | null;
  hasEarlierGap: boolean;
  observedLastSequence: number;
  hasRawEvents: boolean;
  currentRevision: number;
  currentDefinitionRevision: number | null;
  currentCandidateBasis: string | null;
}

export interface HistoryReadPage<T, C> extends HistoryReadMetadata { items: T[]; nextCursor: C | null; endCursor: C | null }
export type HistoryPage = HistoryReadPage<HistorySummary, HistoryCursor>;
export interface HistoryNodeCursor { projectId: string; changeId: string; historyVersion: number; orderSequence: number; orderSlot: number; nodeId: string }
export type HistoryNodePage = HistoryReadPage<HistoryTimelineNode, HistoryNodeCursor>;
export type HistoryNodesById = HistoryReadMetadata & { items: HistoryTimelineNode[] };
export type HistoryMemberTarget = { kind: "node"; nodeId: string } | { kind: "execution"; executionId: string };
export interface HistoryMemberCursor { projectId: string; changeId: string; historyVersion: number; target: HistoryMemberTarget; afterSequence: number }
export type HistoryMemberPage = HistoryReadPage<HistorySummary, HistoryMemberCursor>;
export interface HistoryStepCursor { projectId: string; changeId: string; historyVersion: number; nodeId: string; firstSequence: number; stepId: string }
export type HistoryStepPage = HistoryReadPage<HistoryStepLine, HistoryStepCursor>;
