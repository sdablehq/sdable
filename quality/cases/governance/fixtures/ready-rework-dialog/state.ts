import type { ChangeSummary, ChangeStage } from "@desktop/types/change";
import type { ReviewDraft } from "@desktop/lib/desktop";
export type ReviewFixtureState = {
  savedDraft: ReviewDraft | null;
  comments: ReviewDraft["comments"];
  failRework: boolean;
  failSave: boolean;
  saveCalls: number;
  reworkCalls: ChangeSummary[];
  refreshDraft: () => void;
  remountReview: () => void;
  openRework: () => void;
  setReadyStage: (value: ChangeStage) => void;
  pauseReviewRead: boolean;
  failReviewRead: (error: Error) => void;
};
