export type SummaryRevisionObservation = { revision: number; gap: boolean };

export function observeSummaryRevision(
  applied: number | null,
  revision: number,
): SummaryRevisionObservation | null {
  if (applied !== null && revision <= applied) return null;
  return { revision, gap: applied !== null && revision > applied + 1 };
}

export function primeSummaryRevision(applied: number | null, observed: number | undefined): number | null {
  return applied === null && observed !== undefined ? observed : applied;
}
