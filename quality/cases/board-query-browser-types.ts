import type { ChangeListQuery } from "../../apps/desktop/src/types/changeQuery.ts";
import type { ChangeStage } from "../../apps/desktop/src/types/change.ts";
export type BoardQueryRecord = ChangeListQuery;

interface InsertedBoardChange {
  id: string;
  stage: ChangeStage;
  title: string;
  projectId: string;
  revision: number;
  stageEnteredAtMs: number;
  stageEntryTimes: Record<string, number>;
  hasDescription: boolean;
}

declare global {
  interface Window {
    queryLog: BoardQueryRecord[];
    countLog: BoardQueryRecord[];
    unexpectedBoardCommands: string[];
    queryNotify: (domain?: "change" | "session" | "preview" | "behavior", projectId?: string, resourceId?: string | null) => Promise<void>;
    queryNewChanges: InsertedBoardChange[];
    queryFailures: boolean;
    queryExpire: boolean;
    listCount?: number;
    drawerMotion: string[];
  }
}
