import { getEvidenceReview } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import type { EvidenceReviewSummary } from "../../types/evidenceReview";
import { useContentRead } from "../../state/project/useContentRead";

export type EvidenceReviewReference = Pick<EvidenceReviewSummary, "projectId" | "changeId" | "reviewSessionId">;

export function useEvidenceReview(reference: EvidenceReviewReference | null, revision: number | string, failureLabel: string) {
  const projectId = reference?.projectId ?? null;
  const changeId = reference?.changeId ?? null;
  const reviewSessionId = reference?.reviewSessionId ?? null;
  const identity = JSON.stringify([projectId, changeId, reviewSessionId]);
  const read = useContentRead(projectId, "reviews", identity, String(revision),
    () => getEvidenceReview(projectId!, changeId!, reviewSessionId!), Boolean(reference));
  return { identity, detail: read.value, loading: read.loading,
    error: read.error ? toAppResponseError(read.error, failureLabel) : null, retry: read.retry };
}
