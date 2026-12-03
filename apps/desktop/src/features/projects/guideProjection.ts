import type { GuideRecord } from "../../types/guide";

export type GuideCard = { id: string; current: GuideRecord; accepted?: GuideRecord | undefined; pending?: GuideRecord | undefined; isNew: boolean };
export function projectGuideCards(records: GuideRecord[]): GuideCard[] {
  const groups = new Map<string, GuideRecord[]>();
  for (const record of records) groups.set(record.id, [...(groups.get(record.id) ?? []), record]);
  return [...groups].flatMap(([id, versions]) => {
    const latest = [...versions].sort((a, b) => b.revision - a.revision)[0];
    if (!latest) return [];
    const accepted = versions.filter(r => r.status === "accepted").sort((a, b) => b.revision - a.revision)[0];
    const pending = latest.status === "draft" && (!accepted || latest.revision > accepted.revision) ? latest : undefined;
    return [{ id, current: accepted ?? latest, accepted, pending, isNew: !!pending && !accepted && pending.source === "agentDiscovered" }];
  }).sort((a, b) => Number(!!b.pending) - Number(!!a.pending) || a.current.title.localeCompare(b.current.title));
}
