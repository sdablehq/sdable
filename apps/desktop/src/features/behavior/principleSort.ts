import type { PrincipleRecord } from "../../types/semantics";

export type PrincipleScope = "global" | "project";
export type PrincipleApplication = "base" | "optional";

export type PrincipleSort = {
  scopeFirst: PrincipleScope;
  applicationFirst: PrincipleApplication;
};

export const defaultPrincipleSort: PrincipleSort = {
  scopeFirst: "global",
  applicationFirst: "base",
};

const preferenceKey = "sdable.principles.sort";

export function readPrincipleSort(): PrincipleSort {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(preferenceKey) ?? "null");
    if (!stored || typeof stored !== "object") return defaultPrincipleSort;
    const value = stored as Record<string, unknown>;
    return {
      scopeFirst: value.scopeFirst === "project" ? "project" : "global",
      applicationFirst: value.applicationFirst === "optional" ? "optional" : "base",
    };
  } catch {
    return defaultPrincipleSort;
  }
}

export function writePrincipleSort(sort: PrincipleSort) {
  try { localStorage.setItem(preferenceKey, JSON.stringify(sort)); } catch {  }
}

export function sortPrinciples(
  principles: readonly PrincipleRecord[],
  sort: PrincipleSort,
): PrincipleRecord[] {
  const scopeRank = (principle: PrincipleRecord) =>
    principle.scope.kind === sort.scopeFirst ? 0 : 1;
  const applicationRank = (principle: PrincipleRecord) =>
    principle.application === sort.applicationFirst ? 0 : 1;
  return principles
    .map((principle, index) => ({ principle, index }))
    .sort((left, right) =>
      scopeRank(left.principle) - scopeRank(right.principle)
      || applicationRank(left.principle) - applicationRank(right.principle)
      || left.index - right.index)
    .map(entry => entry.principle);
}
