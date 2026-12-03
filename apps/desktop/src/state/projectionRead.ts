export function createProjectionRead<T>(
  read: () => Promise<T>,
  publish: (value: T) => void,
  failed: (error: unknown) => void,
  retain?: () => () => void,
  canRead: () => boolean = () => true,
  isDeferred: (error: unknown) => boolean = () => false,
) {
  let generation = 0;
  let pending: Promise<void> | null = null;
  let dirty = false;
  const always = () => true;
  const consumers = new Set<() => boolean>();
  const scheduled = new Set<() => boolean>();
  function invalidate(needed: () => boolean = always) {
    generation += 1; dirty = true; consumers.add(needed);
    if (pending) scheduled.add(needed);
  }
  function supersede() { generation += 1; dirty = false; consumers.clear(); scheduled.clear(); }
  function refresh(needed: () => boolean = always): Promise<void> {
    invalidate(needed);
    scheduled.add(needed);
    return drain();
  }
  function drain(): Promise<void> {
    if (pending) return pending;
    let release: (() => void) | undefined;
    const request = Promise.resolve().then(async () => {
      try {
        while (dirty) {
          for (const consumer of consumers) if (!consumer()) consumers.delete(consumer);
          if (!consumers.size) { dirty = false; break; }
          if (!canRead() || ![...scheduled].some(needed => needed())) break;
          dirty = false;
          scheduled.clear();
          const requested = generation;
          try {
            const value = await read();
            if (requested === generation) publish(value);
          } catch (error) {
            if (isDeferred(error) && (requested === generation || dirty)) {
              dirty = true;
              if (canRead() && [...scheduled].some(needed => needed())) continue;
              if (requested === generation) failed(error);
              break;
            }
            if (requested === generation) failed(error);
          }
        }
      } finally {
        pending = null;
        if (!dirty) consumers.clear();
        scheduled.clear();
        release?.();
      }
    });
    pending = request;
    release = retain?.();
    return request;
  }
  const resume = (needed: () => boolean = always) => {
    if (pending || dirty) scheduled.add(needed);
    return dirty ? drain() : pending ?? Promise.resolve();
  };
  return { refresh, ensure: () => pending ?? refresh(), resume, invalidate, supersede, needsRead: () => dirty };
}
