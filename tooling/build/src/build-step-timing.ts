import { performance } from "node:perf_hooks";

export async function timeBuildStep<T>(label: string, body: () => T | Promise<T>): Promise<T> {
  const started = performance.now();
  try {
    return await body();
  } finally {
    console.log(`[build timing] ${label}: ${((performance.now() - started) / 1000).toFixed(3)}s`);
  }
}
