import { useSyncExternalStore } from "react";
import {
  getProjectionSignal,
  subscribeProjectionSignals,
  type ProjectionSignal,
} from "./subscriptions";

const serverSnapshot: ProjectionSignal = {
  sequence: 0,
  revision: 0,
  domain: null,
  projectId: null,
  resourceId: null,
  reason: "initial",
};

export function useProjectionSignal() {
  return useSyncExternalStore(
    subscribeProjectionSignals,
    getProjectionSignal,
    () => serverSnapshot,
  );
}
