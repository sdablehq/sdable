import { getEvidenceOriginal } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import type { EvidenceRecord } from "../../types/evidence";
import { useContentRead } from "../../state/project/useContentRead";

export function useEvidenceOriginal(record: EvidenceRecord, unknownError: string, enabled = true) {
  const identity = [record.projectId, record.changeId, record.id, record.contentHash].join("\u0000");
  const read = useContentRead(record.projectId, "originals", identity, identity,
    () => getEvidenceOriginal(record.projectId, record.changeId, record.id), enabled);
  return {
    identity, state: read.error ? "error" as const : read.loading || !read.loaded ? "loading" as const : "ready" as const,
    ...(read.loaded ? { content: read.value ?? "" } : {}),
    ...(read.error ? { error: toAppResponseError(read.error, unknownError) } : {}),
    retry: read.retry,
  };
}
