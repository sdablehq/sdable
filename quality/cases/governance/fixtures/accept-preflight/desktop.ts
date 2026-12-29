import { createProjectScopes } from "@desktop/state/project/projectScopes";
import type { AcceptObservation } from "@desktop/types/acceptObservation";
import type {AcceptPreflight,AcceptPreparation} from "@desktop/types/change";
import {fixture} from "./state";
export const getProjectionInvalidationRevision=async()=>0;
export const projectScopes=createProjectScopes();
export const listActionExecutions = async () => [];
export const preflightAccept=(project:string,id:string)=>new Promise<AcceptPreflight>((resolve,reject)=>fixture.pendingChecks.push({project,id,resolve,reject}));
export const prepareAccept=(project:string,id:string,revision:number,basis:string)=>new Promise<AcceptPreparation>((resolve,reject)=>fixture.preparations.push({project,id,revision,basis,resolve,reject}));
export const stopAcceptChange=async(projectId:string,changeId:string,executionId:string)=>{fixture.stops??=[];fixture.stops.push({projectId,changeId,executionId});return null;};
export const discardAcceptPreparation=async(project:string,id:string,preparationId:string)=>{fixture.discards.push({project,id,preparationId});};
const command=(operation:"accept"|"recover",project:string,id:string,revision:number,basis:string,preparationId:string|null,commandId:string)=>new Promise<AcceptObservation>((resolve,reject)=>fixture.commands.push({operation,project,id,revision,basis,preparationId,commandId,resolve:progress=>resolve({requestCommandId:commandId,progress,actionExecution:null,closingState:"notClosing",closingObservation:null,observationRevision:1}),reject}));
export const acceptChange=(project:string,id:string,revision:number,basis:string,preparationId:string|null,commandId:string)=>command("accept",project,id,revision,basis,preparationId,commandId);
export const recoverAccept=(project:string,id:string,revision:number,basis:string,commandId:string)=>command("recover",project,id,revision,basis,null,commandId);
export const forceAcceptClosure = (project:string,id:string,revision:number,basis:string,_remaining:unknown[],commandId:string)=>command("recover",project,id,revision,basis,null,commandId);
export const getAcceptProgress=async(...args:string[])=>{fixture.progressReads.push(args);return fixture.durableProgress ? {requestCommandId:args[2],progress:fixture.durableProgress,actionExecution:null,closingState:"notClosing",closingObservation:null,observationRevision:1} : null;};

export const readChangeProjection = async (..._args: unknown[]): Promise<never> => { throw new Error("readChangeProjection is not supplied by the accept-preflight fixture"); };
export const createChange = async (..._args: unknown[]): Promise<never> => { throw new Error("Unexpected change creation during acceptance preflight"); };
