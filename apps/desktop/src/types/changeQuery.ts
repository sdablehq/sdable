import type { ChangeStage } from "./change.ts";
import type { BoardCard } from "./projection.ts";
export type ChangeTimeRange = { stageEnteredFromMs?: number; stageEnteredBeforeMs?: number };
export type ChangeFilters = ChangeTimeRange & { search?: string };
export type ChangeListQuery = ChangeFilters & { stage?: ChangeStage; excludeStage?: ChangeStage; activeOnly?: boolean; cursor?: string | null; page?: number; limit: number };
export type ChangeQueryPage = { items: BoardCard[]; nextCursor: string | null; matchedCount: number; totalCount: number; version: string; countsDeferred?: boolean; page?: number; hasStoppableChanges?: boolean; stopError?: unknown };

export type ChangeCountProjection = { matchedCount: number; totalCount: number; hasStoppableChanges?: boolean };
