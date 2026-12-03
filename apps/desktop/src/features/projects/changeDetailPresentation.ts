import type { ChangeStage } from "../../types/change";

export type ChangeDetailSectionId =
  | "history"
  | "definition"
  | "requirements"
  | "runtime";

export type ChangeDetailTabId = "history" | "definition" | "requirements" | "runtime";

const SECTION_TAB: Record<ChangeDetailSectionId, ChangeDetailTabId> = {
  history: "history",
  definition: "definition",
  requirements: "requirements",
  runtime: "runtime",
};

export const CHANGE_DETAIL_TAB_ORDER: Record<ChangeStage, readonly ChangeDetailTabId[]> = {
  Draft: ["definition", "requirements", "runtime", "history"],
  Running: ["definition", "requirements", "runtime", "history"],
  Ready: ["definition", "requirements", "runtime", "history"],
  Done: ["definition", "requirements", "runtime", "history"],
  Cancelled: ["definition", "requirements", "runtime", "history"],
};

export const CHANGE_DETAIL_SECTION_ORDER: Record<ChangeStage, readonly ChangeDetailSectionId[]> = {
  Draft: ["definition", "requirements", "runtime", "history"],
  Running: ["definition", "requirements", "runtime", "history"],
  Ready: ["definition", "requirements", "runtime", "history"],
  Done: ["definition", "requirements", "runtime", "history"],
  Cancelled: ["definition", "requirements", "runtime", "history"],
};

function sectionPriority(stage: ChangeStage, section: string): number {
  const priority = CHANGE_DETAIL_SECTION_ORDER[stage].indexOf(section as ChangeDetailSectionId);
  if (priority < 0) throw new Error(`Change Detail section has no presentation policy: ${section}`);
  return priority;
}

export function orderChangeDetailSections<T extends { id: string }>(
  stage: ChangeStage,
  sections: readonly T[],
): T[] {
  for (const section of sections) sectionPriority(stage, section.id);
  return [...sections].sort((left, right) => (
    sectionPriority(stage, left.id) - sectionPriority(stage, right.id)
  ));
}

export function groupChangeDetailSections<T extends { id: string }>(
  stage: ChangeStage,
  sections: readonly T[],
): Array<{ id: ChangeDetailTabId; sections: T[] }> {
  const groups = new Map<ChangeDetailTabId, T[]>();
  for (const section of orderChangeDetailSections(stage, sections)) {
    const tab = SECTION_TAB[section.id as ChangeDetailSectionId];
    if (!tab) throw new Error(`Change Detail section has no tab owner: ${section.id}`);
    const group = groups.get(tab);
    if (group) group.push(section);
    else groups.set(tab, [section]);
  }
  const order = CHANGE_DETAIL_TAB_ORDER[stage];
  for (const tab of groups.keys()) {
    if (!order.includes(tab)) throw new Error(`Change Detail tab is not reachable in ${stage}: ${tab}`);
  }
  return order
    .filter((id) => groups.has(id))
    .map((id) => ({ id, sections: groups.get(id)! }));
}

export const CHANGE_DETAIL_DEFAULT_TAB: Record<ChangeStage, ChangeDetailTabId> = {
  Draft: "definition", Running: "runtime", Ready: "requirements", Done: "requirements", Cancelled: "history",
};

export function initialChangeDetailTab(stage: ChangeStage, selected?: ChangeDetailTabId): ChangeDetailTabId {
  return selected ?? CHANGE_DETAIL_DEFAULT_TAB[stage];
}
