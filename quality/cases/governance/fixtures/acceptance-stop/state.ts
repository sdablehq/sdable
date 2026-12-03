import type {AcceptExecution,AcceptProgress} from "@desktop/types/change";
import type {ActionExecution} from "@desktop/types/action";
import type {ChangeRuntimeView} from "@desktop/types/projection";
type Request={resolve:(value?:AcceptExecution|null)=>void;reject:(reason:unknown)=>void};
declare const window: Window & {recoveries: string[][]; action: ActionExecution; publishActions: (actions: ActionExecution[]) => void; stops: {projectId:string;changeId:string;executionId:string}[]; stopRequests:Request[];resolveStop:Request["resolve"];rejectStop:Request["reject"];showPanel:(show:boolean)=>void;publish:(patch:Partial<ChangeRuntimeView>)=>void;progress:AcceptProgress;execution:AcceptExecution};
export const fixture=window;
