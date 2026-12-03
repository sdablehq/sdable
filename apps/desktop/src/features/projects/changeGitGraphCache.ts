import type { ChangeGitGraph } from "../../types/change";

export function createChangeGitGraphCache() {
  const entries = new Map<string, Promise<ChangeGitGraph>>();
  return {
    read(changeId: string, revision: number, load: () => Promise<ChangeGitGraph>, refresh = false) {
      const key = JSON.stringify([changeId, revision]);
      if (!refresh && entries.has(key)) return entries.get(key)!;
      const pending = Promise.resolve().then(load).catch((error: unknown) => {
        if (entries.get(key) === pending) entries.delete(key);
        throw error;
      });
      entries.delete(key);
      entries.set(key, pending);
      if (entries.size > 32) entries.delete(entries.keys().next().value!);
      return pending;
    },
  };
}
export const changeGitGraphCache = createChangeGitGraphCache();
