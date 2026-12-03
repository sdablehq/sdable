import type * as Desktop from "@desktop/lib/desktop";
import type {AcceptExecution} from "@desktop/types/change";
import {fixture} from "./state";
export const stopAcceptChange:typeof Desktop.stopAcceptChange=(projectId,changeId,executionId)=>new Promise<AcceptExecution|null>((resolve,reject)=>{
 fixture.stops.push({projectId,changeId,executionId});
 const settle=(value:AcceptExecution|null=null)=>resolve(value);
 fixture.stopRequests??=[];fixture.stopRequests.push({resolve:settle,reject});fixture.resolveStop=settle;fixture.rejectStop=reject;
});

export const listAttemptServices:typeof Desktop.listAttemptServices=async()=>[];
export const readAttemptServiceLogs:typeof Desktop.readAttemptServiceLogs=async()=>[];

export const getAcceptProgress = async (..._args: unknown[]): Promise<never> => { throw new Error("getAcceptProgress is not supplied by the acceptance-stop fixture"); };
export const readChangeProjection = async (..._args: unknown[]): Promise<never> => { throw new Error("readChangeProjection is not supplied by the acceptance-stop fixture"); };
export const getPreviewRuntimeStatus = async (..._args: unknown[]): Promise<never> => { throw new Error("getPreviewRuntimeStatus is not supplied by the acceptance-stop fixture"); };
export const previewRuntimeAction = async (..._args: unknown[]): Promise<never> => { throw new Error("previewRuntimeAction is not supplied by the acceptance-stop fixture"); };
export const listActionExecutions = async (..._args: unknown[]): Promise<never> => { throw new Error("listActionExecutions is not supplied by the acceptance-stop fixture"); };
export const preflightAccept = async (..._args: unknown[]): Promise<never> => { throw new Error("preflightAccept is not supplied by the acceptance-stop fixture"); };
export const prepareAccept = async (..._args: unknown[]): Promise<never> => { throw new Error("prepareAccept is not supplied by the acceptance-stop fixture"); };
export const discardAcceptPreparation = async (..._args: unknown[]): Promise<never> => { throw new Error("discardAcceptPreparation is not supplied by the acceptance-stop fixture"); };

export const getProjectionInvalidationRevision = async () => 0;

export const getDefinitionSaveCommand: typeof Desktop.getDefinitionSaveCommand = async () => { throw new Error("Definition save is outside this fixture"); };
export const invoke: typeof Desktop.invoke = async () => { throw new Error("Definition operation is outside this fixture"); };
