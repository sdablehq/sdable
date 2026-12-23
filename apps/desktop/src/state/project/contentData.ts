import type { ChangeVerificationRead } from "../../types/projection";
import type { EvidenceReviewDetail, EvidenceReviewPage } from "../../types/evidenceReview";

export type ContentRead<T> = {
  value: T | null;
  loading: boolean;
  loaded: boolean;
  error: unknown;
  basis: string | null;
};
export type VisionDocument = { path: string; content: string };
export type ProjectContent = {
  visions: Record<string, ContentRead<VisionDocument | null>>;
  originals: Record<string, ContentRead<string>>;
  captures: Record<string, ContentRead<string>>;
  reviews: Record<string, ContentRead<EvidenceReviewDetail>>;
  reviewLists: Record<string, ContentRead<EvidenceReviewPage>>;
  changeVerification: Record<string, ContentRead<ChangeVerificationRead>>;
};
export function createProjectContent(): ProjectContent {
  return { visions: {}, originals: {}, captures: {}, reviews: {}, reviewLists: {}, changeVerification: {} };
}
export function emptyContentRead<T>(): ContentRead<T> {
  return { value: null, loading: false, loaded: false, error: null, basis: null };
}
