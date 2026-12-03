import type { ActionStep } from "../../types/action";
import { progressRelations } from "../../components/ui/progressRelations";

export function executionGraph(steps: ActionStep[]) {
  return progressRelations(steps.map(step => ({
    id: step.key,
    status: step.status,
    ...(step.dependsOn == null ? {} : { dependsOn: step.dependsOn, relations: "known" as const }),
  })));
}
