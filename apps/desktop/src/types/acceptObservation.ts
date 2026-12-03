import type { ActionExecution } from "./action.ts";
import type { AcceptProgress, AcceptClosingState, AcceptClosing } from "./change.ts";

export interface AcceptObservation {
  requestCommandId: string;
  progress: AcceptProgress;
  actionExecution: ActionExecution | null;
  observationRevision: number;
  closingState: AcceptClosingState;
  closingObservation: AcceptClosing | null;
}
