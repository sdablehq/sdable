import type { Change } from "../../types/change";
import type { Translation } from "../../i18n/locales";

export function planActionTitle(change: Pick<Change, "stage" | "delivery" | "definitionDocuments" | "frozenDefinition">, t: Translation): string {
  if (change.delivery || change.definitionDocuments || (change.stage !== "Draft" && change.frozenDefinition)) return t.definitionAdjustMessageTitle;
  return change.stage === "Draft" ? t.generatePlan : t.refinePlanMessageTitle;
}
