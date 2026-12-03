import { readChangeProjection } from "../lib/desktop";
import { ChangeDetailReads } from "./changeDetailReads";
import { subscribeProjectionSignals } from "./subscriptions";

export const changeDetailReads = new ChangeDetailReads(readChangeProjection, (scope, changeId, invalidate) =>
  subscribeProjectionSignals(signal => {
    if (signal.reason === "initial" || signal.projectId && signal.projectId !== scope.projectId) return;
    if (signal.domain === "session" || signal.domain === "preview" || signal.coordinatorOnly || signal.workflowControl || signal.workRoundSummary) return;
    if (signal.resourceId && signal.resourceId !== changeId) return;
    invalidate(signal.sequence);
  }));
