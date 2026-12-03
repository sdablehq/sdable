import type { AttemptResourceMetrics } from "../../types/runtime.ts";

export function updateResourceHistory(history: AttemptResourceMetrics[], next: AttemptResourceMetrics | null): AttemptResourceMetrics[] {
  if (!next) return [];
  if (history.at(-1)?.generation !== next.generation) return [next];
  if (history.some(sample => sample.sampledAtMs === next.sampledAtMs)) {
    return history.map(sample => sample.sampledAtMs === next.sampledAtMs ? next : sample);
  }
  return [...history.filter(sample => sample.sampledAtMs >= next.sampledAtMs - 120_000).slice(-59), next];
}
