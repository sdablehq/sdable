import { listEvidenceReviews } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { useContentRead } from "../../state/project/useContentRead";

export function useEvidenceReviews(projectId: string, changeId: string | null, revision: number, failureLabel: string) {
  const identity = JSON.stringify([projectId, changeId]);
  const read = useContentRead(projectId, "reviewLists", identity, String(revision),
    () => listEvidenceReviews(projectId, changeId!), Boolean(changeId));
  return { identity, page: read.value, loading: read.loading,
    error: read.error ? toAppResponseError(read.error, failureLabel) : null, retry: read.retry };
}
