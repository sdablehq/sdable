import { randomUUID } from 'node:crypto';
import { types } from 'node:util';
import type { RuntimeErrorDiagnostic, DiagnosticValue } from './diagnostic-contract.generated.ts';
import { diagnosticText, sensitiveDiagnosticKey } from './diagnostic-disclosure.ts';
export type { DiagnosticValue } from './diagnostic-contract.generated.ts';
export type ErrorDiagnostic = RuntimeErrorDiagnostic;

const errorIds = new WeakMap<object, string>();
const settledIdentities = new WeakMap<object, { id: string | undefined }>();
const ownedHandling = new WeakMap<object, unknown[]>();
const properties = new WeakMap<object, Map<string, { value?: unknown; failed?: boolean }>>();
const enumerations = new WeakMap<object, { keys?: string[]; failed?: boolean }>();
const arrays = new WeakMap<object, { array:boolean; failed?:boolean }>();
const DEPTH_LIMIT = 8, ITEM_LIMIT = 50, NODE_LIMIT = 128, TEXT_LIMIT = 4096;
function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && (typeof value === 'object' || typeof value === 'function');
}
function observed(input: object, key: string): { value?: unknown; failed?: boolean } {
  let cache = properties.get(input);
  if (!cache) { cache = new Map(); properties.set(input, cache); }
  const prior = cache.get(key);
  if (prior) {
    if (!types.isProxy(input) && !prior.failed) {
      const descriptor = Object.getOwnPropertyDescriptor(input,key);
      if (descriptor && 'value' in descriptor) return {value:descriptor.value};
    }
    return prior;
  }
  let result: { value?: unknown; failed?: boolean };
  try { result = {value:Reflect.get(input,key)}; } catch { result = {failed:true}; }
  cache.set(key,result); return result;
}
export function errorMessage(error: unknown): string { return errorDiagnostics(error).message; }
export function hasErrorCode(error: unknown, code: string): boolean { return isRecord(error) && observed(error,'code').value === code; }
export function isCommitUncertain(error: unknown): boolean { return isRecord(error) && observed(error,'commitUncertain').value === true; }

export function appendHandlingError(primary: unknown, secondary: unknown): Error {
  const error = types.isNativeError(primary) ? primary : new Error(errorMessage(primary),{cause:primary});
  const handling = types.isNativeError(secondary) ? secondary : new Error(errorMessage(secondary),{cause:secondary});
  ownedHandling.set(error,[...(ownedHandling.get(error) ?? []),handling]);
  return error;
}

export function errorDiagnostics(error: unknown): ErrorDiagnostic {
  const losses: {reason:string;path:string;omittedCount?:number}[] = [];
  const seen = new Set<object>();
  let dataRemaining = 256;
  function loss(reason:string,path:string,omittedCount?:number) {
    if (losses.length < ITEM_LIMIT && !losses.some(loss=>loss.reason===reason && loss.path===path)) {
      losses.push({reason,path,...(omittedCount===undefined?{}:{omittedCount})});
    }
  }
  function get(input:object,key:string,path:string):unknown {
    const result = observed(input,key);
    if (result.failed) loss('getterFailed',`${path}.${key}`);
    return result.value;
  }
  function array(input:object,path:string):boolean {
    let result=arrays.get(input);
    if (!result) { try {result={array:Array.isArray(input)};} catch {result={array:false,failed:true};} arrays.set(input,result); }
    if (result.failed) loss('getterFailed',path);
    return result.array;
  }
  function length(input:object,path:string):number {
    const result=get(input,'length',path);
    return typeof result==='number' && Number.isSafeInteger(result) && result>=0?result:0;
  }
  function text(input:unknown,path:string):string {
    let result=diagnosticText(isRecord(input)?'Error detail unavailable':String(input));
    if (result.length>TEXT_LIMIT) {loss('textLimit',path,result.length-TEXT_LIMIT);result=result.slice(0,TEXT_LIMIT);}
    return result;
  }
  function identity(input:object):string|undefined {
    const prior=settledIdentities.get(input);if(prior)return prior.id;
    if(types.isNativeError(input) && !errorIds.has(input))errorIds.set(input,randomUUID());
    const path=new Set<object>(), native:object[]=[];
    let current:unknown=input;
    for(let depth=0;depth<DEPTH_LIMIT && isRecord(current);depth++) {
      if(path.has(current))break;path.add(current);
      const direct=get(current,'errorId','$'),data=get(current,'data','$');
      const dataId=isRecord(data)?get(data,'errorId','$.data'):undefined;
      if(typeof direct==='string' && direct)return direct;
      if(typeof dataId==='string' && dataId)return dataId;
      if(typeof get(current,'code','$')==='number' && data!==undefined)return undefined;
      const settled=settledIdentities.get(current);if(settled)return settled.id;
      if(types.isNativeError(current))native.push(current);
      current=get(current,'cause','$');
    }
    const owner=native.at(-1);if(!owner)return undefined;
    const id=errorIds.get(owner)??randomUUID();errorIds.set(owner,id);
    settledIdentities.set(owner,{id});return id;
  }
  function value(input:unknown,depth:number,path:string):DiagnosticValue {
    if(depth>=DEPTH_LIMIT || dataRemaining--<=0){loss('dataLimit',path);return '[Further diagnostic data omitted]';}
    if(input===null || typeof input==='boolean')return input;
    if(typeof input==='string')return text(input,path);
    if(typeof input==='number')return Number.isFinite(input)?input:String(input);
    if(!isRecord(input))return text(input,path);
    if(seen.has(input)){loss('cycle',path);return '[Circular diagnostic data omitted]';}seen.add(input);
    if(array(input,path)) {
      const count=length(input,path);if(count>ITEM_LIMIT)loss('itemLimit',path,count-ITEM_LIMIT);
      return Array.from({length:Math.min(count,ITEM_LIMIT)},(_,i)=>value(get(input,String(i),path),depth+1,`${path}[${i}]`));
    }
    let enumeration=enumerations.get(input);
    if(!enumeration || !types.isProxy(input)) {
      try {enumeration={keys:Object.keys(input)};}catch{enumeration={failed:true};}enumerations.set(input,enumeration);
    }
    if(enumeration.failed){loss('getterFailed',path);return '[Diagnostic keys unavailable]';}
    const keys=enumeration.keys??[];if(keys.length>ITEM_LIMIT)loss('itemLimit',path,keys.length-ITEM_LIMIT);
    return Object.fromEntries(keys.slice(0,ITEM_LIMIT).map(key=>[key,sensitiveDiagnosticKey(key)?'[redacted by Sdable]':value(get(input,key,path),depth+1,`${path}.${key}`)]));
  }
  const result:ErrorDiagnostic={name:'Error',message:'Error detail unavailable'};
  if(types.isNativeError(error)) {
    const provisional=errorIds.get(error)??randomUUID();errorIds.set(error,provisional);result.errorId=provisional;
  }
  type Work={input:unknown;result:ErrorDiagnostic;depth:number;path:string};
  const queue:Work[]=[{input:error,result,depth:0,path:'$'}];
  const data: {input:unknown;result:ErrorDiagnostic;depth:number;path:string}[]=[];
  function enqueue(input:unknown,depth:number,path:string):ErrorDiagnostic {
    const result:ErrorDiagnostic={name:'Error',message:'Further causes omitted'};
    if(queue.length>=NODE_LIMIT || depth>=DEPTH_LIMIT){loss('causeLimit',path);return result;}
    queue.push({input,result,depth,path});return result;
  }
  try {
    for(let index=0;index<queue.length;index++) {
      const task=queue[index]!,{input,result,depth,path}=task;
      if(!isRecord(input)){result.message=text(input,`${path}.message`);continue;}
      if(seen.has(input)){result.message='Circular cause omitted';loss('cycle',path);continue;}seen.add(input);
      const id=identity(input);settledIdentities.set(input,{id});if(id)result.errorId=id;else delete result.errorId;
      const name=get(input,'name',path),message=get(input,'message',path);
      result.name=typeof name==='string'?text(name,`${path}.name`):'Error';
      result.message=typeof message==='string'?text(message,`${path}.message`):'Error detail unavailable';
      const code=get(input,'code',path),stack=get(input,'stack',path);
      if(typeof code==='number' || typeof code==='string')result.code=code;
      if(typeof stack==='string')result.stack=text(stack,`${path}.stack`);
      const cause=get(input,'cause',path);if(cause!==undefined)result.causes=[enqueue(cause,depth+1,`${path}.cause`)];
      const legacy=get(input,'handlingErrors',path)??get(input,'errors',path);
      const attachments=ownedHandling.get(input)??[];
      const handling:unknown[]=[];
      if(isRecord(legacy) && array(legacy,`${path}.handlingErrors`)) {
        const count=length(legacy,`${path}.handlingErrors`);if(count>8)loss('handlingLimit',`${path}.handlingErrors`,count-8);
        for(let i=0;i<Math.min(count,8);i++)handling.push(get(legacy,String(i),`${path}.handlingErrors`));
      }
      handling.push(...attachments);
      if(handling.length>8)loss('handlingLimit',`${path}.handlingErrors`,handling.length-8);
      if(handling.length)result.handlingErrors=handling.slice(0,8).map((item,i)=>enqueue(item,depth+1,`${path}.handlingErrors[${i}]`));
      const attached=get(input,'data',path);if(attached!==undefined)data.push({input:attached,result,depth,path:`${path}.data`});
    }
    for(const task of data)task.result.data=value(task.input,task.depth+1,task.path);
  } catch {
    loss('collectionFailed','$');
  }
  if(losses.length)result.diagnosticLosses=losses;
  return result;
}
