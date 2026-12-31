export const AUTO_READ_MAX_CONCURRENT = 3;

let active = 0;
const inFlight = new Map<string, Promise<unknown>>();
const waiting: (() => void)[] = [];

export function scheduleAutoRead<T>(key: string, run: () => Promise<T>): Promise<T> {
  const existing = inFlight.get(key);
  if (existing) return existing as Promise<T>;
  const promise = new Promise<T>((resolve, reject) => {
    const finish = () => {
      active -= 1;
      inFlight.delete(key);
      waiting.shift()?.();
    };
    const execute = () => {
      active += 1;
      Promise.resolve().then(run).then(
        value => { finish(); resolve(value); },
        error => { finish(); reject(error); },
      );
    };
    if (active < AUTO_READ_MAX_CONCURRENT) execute();
    else waiting.push(execute);
  });
  inFlight.set(key, promise);
  return promise;
}

export function resetAutoReadScheduler(): void {
  active = 0;
  inFlight.clear();
  waiting.length = 0;
}
