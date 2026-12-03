import type {CheckItem} from "@desktop/types/checks";
import type {AcceptExecution,AcceptPreparation,AcceptPreflight,AcceptPreflightBlocker,AcceptProgress} from "@desktop/types/change";
import type {ProjectionSignal} from "@desktop/actions/subscriptions";
import type {AcceptPendingCommand} from "@desktop/features/projects/acceptExecution";
export type Check={project:string;id:string;done?:boolean;resolve:(value:AcceptPreflight)=>void;reject:(reason:unknown)=>void};
export type Preparation={project:string;id:string;revision:number;basis:string;resolve:(value:AcceptPreparation)=>void;reject:(reason:unknown)=>void};
export type Command={operation:"accept"|"recover";project:string;id:string;revision:number;basis:string;preparationId:string|null;commandId:string;done?:boolean;resolve:(value:AcceptProgress)=>void;reject:(reason:unknown)=>void};
export type BackendSignal={revision:number;domain:NonNullable<ProjectionSignal["domain"]>;projectId:string;resourceId?:string|null};
declare const window: Omit<Window,"show"> & {
 observedSignals:ProjectionSignal[];pauseReads:(paused:boolean)=>void;preparations:Preparation[];discards:{project:string;id:string;preparationId:string}[];reworks:unknown[];pendingChecks:Check[];commands:Command[];progressReads:unknown[][];errors:unknown[];pendingAcceptCommands:AcceptPendingCommand[];
 stops:{projectId:string;changeId:string;executionId:string}[];durableProgress?:AcceptProgress|null;
 setEnglish:(english:boolean)=>void;changeProject:(project:string)=>void;changeIds:(ids:string[])=>void;showEnvironment:(checks:CheckItem[]|null)=>void;showExternalFocus:(show:boolean)=>void;
 publishExecution:(execution:AcceptExecution|null)=>void;changeRevision:(revision:number)=>void;show:(mounted:boolean)=>void;draft:(draft:boolean)=>void;
 resolveCheck:(id:string,blockers?:AcceptPreflightBlocker[],index?:number,revision?:number,basis?:string,operation?:AcceptPreflight["operation"],basisChanges?:AcceptPreflight["basisChanges"],facts?:Partial<AcceptPreflight>)=>void;resolveAll:()=>void;rejectCheck:(id:string)=>void;finishCommand:(fail?:boolean)=>void;
 signal:(fields?:Partial<ProjectionSignal>)=>Promise<void>;backendSignal:((payload:BackendSignal)=>Promise<void>)|null;
};
export const fixture=window;
