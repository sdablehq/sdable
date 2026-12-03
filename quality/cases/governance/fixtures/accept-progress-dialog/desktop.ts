import type * as Desktop from "@desktop/lib/desktop";
import {fixture} from "./state";
export const stopAcceptChange:typeof Desktop.stopAcceptChange=async(...args)=>{fixture.stops.push(args);return null;};
export const listAttemptServices:typeof Desktop.listAttemptServices=async()=>[];
export const readAttemptServiceLogs:typeof Desktop.readAttemptServiceLogs=async()=>[];

export const acceptChange:typeof Desktop.acceptChange=async(...args)=>{fixture.accepts.push(args);throw new Error("Observation must not dispatch Accept");};
export const recoverAccept:typeof Desktop.recoverAccept=async(...args)=>{fixture.accepts.push(args);throw new Error("Observation must not dispatch recovery");};

import { acceptPreflightFixture } from "../../../../fixtures/data/domain-data";
export const preflightAccept:typeof Desktop.preflightAccept=async(projectId,changeId)=>acceptPreflightFixture({projectId,changeId,revision:4,eligible:true,operation:"recover",acceptanceBasis:"original-accepted-basis",basisChanges:null});
export const forceAcceptClosure:typeof Desktop.forceAcceptClosure=async(projectId,changeId,revision,basis,remaining,commandId)=>{
 fixture.forces.push(remaining); fixture.forceArgs.push([projectId,changeId,revision,basis,remaining,commandId]);
 return {requestCommandId:commandId??"force-request",progress:{projectId,changeId,revision:4,commandId:"command",done:false,failed:false,failure:null,steps:[]},actionExecution:null,closingState:"notClosing",closingObservation:null,observationRevision:100};
};
export const getAcceptProgress:typeof Desktop.getAcceptProgress=async(_projectId,_changeId,commandId)=>{fixture.reads.push(commandId);return fixture.readObservation??null;};

export const readChangeProjection = async (..._args: unknown[]): Promise<never> => { throw new Error("readChangeProjection is not supplied by the accept-progress-dialog fixture"); };
export const getPreviewRuntimeStatus = async (..._args: unknown[]): Promise<never> => { throw new Error("getPreviewRuntimeStatus is not supplied by the accept-progress-dialog fixture"); };
export const previewRuntimeAction = async (..._args: unknown[]): Promise<never> => { throw new Error("previewRuntimeAction is not supplied by the accept-progress-dialog fixture"); };
export const listActionExecutions = async (..._args: unknown[]): Promise<never> => { throw new Error("listActionExecutions is not supplied by the accept-progress-dialog fixture"); };
export const prepareAccept = async (..._args: unknown[]): Promise<never> => { throw new Error("prepareAccept is not supplied by the accept-progress-dialog fixture"); };
export const discardAcceptPreparation = async (..._args: unknown[]): Promise<never> => { throw new Error("discardAcceptPreparation is not supplied by the accept-progress-dialog fixture"); };

export const getProjectionInvalidationRevision = async () => 0;

export const getDefinitionSaveCommand: typeof Desktop.getDefinitionSaveCommand = async () => { throw new Error("Definition save is outside this fixture"); };
export const invoke: typeof Desktop.invoke = async () => { throw new Error("Definition operation is outside this fixture"); };
