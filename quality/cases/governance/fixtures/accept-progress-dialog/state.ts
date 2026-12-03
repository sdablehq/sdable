import type {AcceptExecution} from "@desktop/types/change";
import type {ActionExecution} from "@desktop/types/action";
import type { AcceptObservation } from "@desktop/types/acceptObservation";
import type { AcceptClosingRemaining } from "@desktop/types/change";
import type {State} from "./entry";
declare const window: Window & {startOperation: (commandId?: string) => void; observationRevision: number; observePair: (view: AcceptObservation)=>void; forceArgs: unknown[][]; readObservation?: AcceptObservation | null; forces: AcceptClosingRemaining[][]; reads: string[]; accepts: unknown[][]; stops: string[][]; recoveries: string[][]; publish: (patch: Partial<State>)=>void; action: ActionExecution; execution: AcceptExecution};
export const fixture=window;
