import { useEffect, useState } from "react";
import { useStore } from "zustand";
import { useProjectScope } from "./useProjectStore";
import { readContent, retainContent } from "./contentReads";
import { emptyContentRead, type ContentRead, type ProjectContent } from "./contentData";
import { subscribeReadAdmission } from "../../actions/readAdmission";

type Bucket = keyof ProjectContent;
type Value<K extends Bucket> = ProjectContent[K][string] extends ContentRead<infer T> ? T : never;
const empty = emptyContentRead<unknown>();
export function useContentRead<K extends Bucket>(
  projectId: string | null, bucket: K, identity: string, basis: string,
  load: () => Promise<Value<K>>, enabled: boolean,
) {
  const scope = useProjectScope(projectId);
  const [retry, setRetry] = useState(0);
  const value = useStore(scope.store, state => (state.content[bucket][identity] ?? empty) as ContentRead<Value<K>>);
  useEffect(() => enabled ? retainContent(scope, bucket, identity) : undefined, [scope, bucket, identity, enabled]);
  useEffect(() => {
    if (!enabled) return;
    const refresh = () => { void readContent(scope, bucket, identity, basis, load); };
    void readContent(scope, bucket, identity, basis, load, retry > 0);
    return subscribeReadAdmission(refresh);
  }, [scope, bucket, identity, basis, retry, enabled]);
  return { ...value, loading: enabled && (!value.loaded && !value.error || value.loading), retry: () => setRetry(current => current + 1) };
}
