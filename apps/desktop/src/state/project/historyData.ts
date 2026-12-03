import type {
  HistoryCursor, HistoryEvent, HistoryMemberCursor, HistoryNodeCursor, HistoryReadMetadata,
  HistoryStepCursor, HistoryStepLine, HistorySummary, HistoryTimelineNode,
} from "../../types/history";

export type HistoryPageData<T, C> = {
  items: T[]; nextCursor: C | null; endCursor: C | null;
  loaded: boolean; pending: boolean; error: unknown;
};
export type HistoryDetailData = { value?: HistoryEvent; pending: boolean; error: unknown };
export type HistoryReadingData = {
  metadata: HistoryReadMetadata | null;
  nodeRefresh: { pending: boolean; error: unknown };
  main: HistoryPageData<HistoryTimelineNode, HistoryNodeCursor>;
  raw: HistoryPageData<HistorySummary, HistoryCursor>;
  steps: Record<string, HistoryPageData<HistoryStepLine, HistoryStepCursor>>;
  members: Record<string, HistoryPageData<HistorySummary, HistoryMemberCursor>>;
  details: Record<string, HistoryDetailData>;
};
export function emptyHistoryPage<T, C>(): HistoryPageData<T, C> {
  return { items: [], nextCursor: null, endCursor: null, loaded: false, pending: false, error: null };
}
export function createHistoryReadingData(): HistoryReadingData {
  return { metadata: null, nodeRefresh: { pending: false, error: null }, main: emptyHistoryPage(),
    raw: emptyHistoryPage(), steps: {}, members: {}, details: {} };
}
