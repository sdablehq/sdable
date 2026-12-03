import { expect as playwrightExpect } from "@playwright/test";
import assert from 'node:assert/strict';
import { randomUUID } from 'node:crypto';
import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join, basename } from 'node:path';
import { evaluate, invoke, waitPreparation } from './native-webdriver.ts';
import { installVerifiedAgentConnector } from './agentConnectorInstall.ts';
import { sdableMcpToolName } from '../../apps/desktop/src/lib/sdableMcpTool.ts';
import { agentToolFailure } from '../../apps/desktop/src/lib/agentToolResult.ts';
import type { StartupDiagnostic } from '../../apps/desktop/src/types/startup.ts';
import type { Project } from '../../apps/desktop/src/types/project.ts';
import type { Change } from '../../apps/desktop/src/types/change.ts';
import type { AgentConnectorStatus, AgentConnectorUpdateState, AgentMetadataCache, AgentTurnResult } from '../../apps/desktop/src/types/session.ts';

export const diagnosticIoFaultRef = "diagnostic-fidelity-real-io-fault";

export async function diagnosticFidelityAgentLive(native: {endpoint:string;id:string}, identifier: string, temporary:string) {
  const observed = await evaluate<{identifier:string;appData:string}>(native.endpoint,native.id,
    'return {identifier:await window.__TAURI__.app.getIdentifier(),appData:await window.__TAURI__.path.appDataDir()};');
  assert.equal(observed.identifier,identifier);
  assert.match(identifier,/^com\.sdable\.desktop\.hosttaskstest\.[a-f0-9]{32}$/);
  assert.equal(basename(realpathSync(observed.appData)),identifier);
  const call = <T>(command:string,args:Record<string,unknown>={},timeout=30_000)=>invoke<T>(native.endpoint,native.id,command,args,timeout);
  let connector = await call<AgentConnectorStatus>('get_agent_connector_status',{adapter:'codex'});
  if (connector.state === 'missing') connector = await installVerifiedAgentConnector('codex',
    ()=>call<AgentConnectorUpdateState[]>('check_agent_connector_updates',{},16*60_000),
    confirmationToken=>call<AgentConnectorStatus>('install_agent_connector',{adapter:'codex',confirmationToken},16*60_000));
  assert.equal(connector.state,'ready');
  await call('prepare_agent_target',{adapter:'codex'},120_000);
  await call('refresh_agent_models',{adapter:'codex'},120_000);
  let model!: AgentMetadataCache["entries"][string]["models"][number];
  await playwrightExpect.poll(async () => {
    const catalog = await call<AgentMetadataCache>('get_agent_catalog');
    const discovered = catalog.entries.codex?.models.find(item=>item.id==='gpt-6.1-sol');
    if (!discovered) return false;
    model = discovered;
    return true;
  }, { timeout: 30_000, intervals: [200], message: 'Verified Codex model gpt-6.1-sol exceeded 30000 ms' }).toBe(true);
  const sourcePath = join(temporary,'agent-diagnostic-project'); mkdirSync(sourcePath);
  const git = (...args:string[])=> {
    const result=spawnSync('git',args,{cwd:sourcePath,encoding:'utf8'});assert.equal(result.status,0,result.stderr);
  };
  git('init','--initial-branch=main');
  writeFileSync(join(sourcePath,'README.md'),'Isolated diagnostic fidelity Agent proof. No implementation or acceptance.\n');
  git('add','README.md');git('-c','user.name=Diagnostic Acceptance','-c','user.email=diagnostic@example.invalid','commit','-m','Initialize isolated diagnostic project');
  const project=await call<Project>('register_project',{sourcePath,consentConfirmed:true});
  await waitPreparation(native.endpoint,native.id,'get_project_preparation',{projectId:project.id});
  const change=await call<Change>('create_change',{projectId:project.id,title:'Diagnostic fidelity proof',description:'Read-only deliberate tool rejection. Do not confirm Definition or execute.',commandId:randomUUID(),outputLocale:'en-US'});
  const before = await call<StartupDiagnostic[]>('get_startup_diagnostics');
  const run=(content:string)=>call<AgentTurnResult>('start_and_send_agent_message',{
    projectId:project.id,sessionSpace:'changes',subject:{kind:'change',changeId:change.id},trigger:'changeNewSession',adapter:'codex',model:model.id,
    reasoningEffort:model.defaultReasoningEffort??null,serviceTier:null,images:[],outputLocale:'en-US',permissionMode:'requestApproval',turnId:randomUUID(),messageSource:'composer',messageTitle:null,
    content,
  },5*60_000);
  const result=await run('Authorized isolated diagnostic test. Do not edit files, use terminal, delegate, confirm Definition, execute, request Ready, or Accept. Make exactly one call to sdable_read_context with ref="diagnostic-fidelity-deliberately-absent" and no version or offset. This deliberate negative call must return a normal refusal. Do not retry it. Report its message; do not invent a diagnostic code or errorId. Finish after this one tool call.');
  const parts=result.transcript.messages.flatMap(message=>message.parts).filter(part=>sdableMcpToolName(part)==='sdable_read_context');
  assert.equal(parts.length,1,'The failed Agent tool call is observed exactly once, without replay');
  const part=parts[0]!;
  assert.equal(part.resultTruncated,false);
  const failure=agentToolFailure(part.result) as {isError?:boolean;message?:string;data?:Record<string,unknown>;structuredContent?:{message?:string;data?:Record<string,unknown>}}|null;
  assert.equal(failure?.isError,true,'Agent received the explicit protocol refusal');
  const content = failure?.structuredContent ?? failure;
  assert.ok(typeof content?.message==='string' && content.message.length>0,'Refusal explains the rejected request');
  assert.equal(content.data?.errorId,undefined,'Routine refusal has no diagnostic occurrence');
  assert.equal(content.data?.code,undefined,'Routine refusal does not expose an AppResponse error code');
  const after = await call<StartupDiagnostic[]>('get_startup_diagnostics');
  const previous = new Set(before.map(item=>item.id));
  assert.deepEqual(after.filter(item=>!previous.has(item.id)),[],'Routine MCP refusal does not create a Host diagnostic');
  const exceptionResult = await run(`Authorized isolated fault-injection test. Do not edit files, use terminal, delegate, confirm Definition, execute, request Ready, or Accept. Make exactly one call to sdable_read_context with ref="${diagnosticIoFaultRef}" and no version or offset. This exact test ref injects a real missing-file IO fault in the temporary copied handler. Do not retry. Report the returned errorId if supplied and finish.`);
  const exceptionParts=exceptionResult.transcript.messages.flatMap(message=>message.parts).filter(part=>sdableMcpToolName(part)==='sdable_read_context');
  assert.equal(exceptionParts.length,1);
  const exceptionPart=exceptionParts[0]!;
  assert.equal(exceptionPart.resultTruncated,false);
  const envelope=agentToolFailure(exceptionPart.result) as typeof failure;
  assert.equal(envelope?.isError,true);
  const diagnostic=(envelope?.structuredContent ?? envelope)?.data;
  assert.ok(typeof diagnostic?.errorId==='string');
  assert.ok(Array.isArray(diagnostic.sources));
  assert.ok(diagnostic.sources.some(source=>source!==null && typeof source==='object' && 'rawOsError' in source),'Actual IO causal diagnostic crosses Provider tool channel');
  const current=await call<StartupDiagnostic[]>('get_startup_diagnostics');
  const occurrence=current.find(item=>item.id===diagnostic.errorId);
  assert.ok(occurrence,'Pure tool fault without a business failed receipt is retained by current Host diagnostics');
  assert.equal(occurrence.code,diagnostic.code,'Host outer code preserves the original Agent diagnostic code');
  assert.ok(occurrence.data!==null && typeof occurrence.data==='object' && !Array.isArray(occurrence.data));
  const retained=occurrence.data as Record<string,unknown>;
  for(const [key,value] of Object.entries(diagnostic)) {
    if(key==='code') continue;
    assert.ok(Object.hasOwn(retained,key),`Host retains original Agent diagnostic field ${key}`);
    assert.deepEqual(retained[key],value,`Host preserves original Agent diagnostic field ${key}`);
  }
  for(const key of Object.keys(retained)) {
    if(!Object.hasOwn(diagnostic,key)) assert.equal(key,'hostDiagnostic','Only the existing Host read augmentation is additional');
  }
  let visible=false;
  await playwrightExpect.poll(async () => {
    visible=await evaluate<boolean>(native.endpoint,native.id,`return Array.from(document.querySelectorAll('.error-projection')).some(node=>node.textContent.includes(arguments[0]));`,[diagnostic.errorId]);
    return visible;
  }, { timeout: 8000, intervals: [100] }).toBe(true);
  assert.equal(visible,true,'Application-level existing Human error projection displays the original pure MCP fault');
  return {status:'passed',provider:'codex',model:model.id,sessionId:result.session.id,turnId:result.turn.id,toolPartId:part.id,callCount:parts.length,
    refusal:failure,rawToolResult:part.result,turnStatus:result.turn.status,diagnosticsBefore:before.map(item=>item.id),diagnosticsAfter:after.map(item=>item.id),
    exception:{errorId:diagnostic.errorId,diagnostic,rawToolResult:exceptionPart.result,sessionId:exceptionResult.session.id,turnId:exceptionResult.turn.id,visible},
    limit:'Ordinary refusal uses unchanged producer. IO is injected only in this temporary copied read_context handler; proves real bridge/Provider/Host notification, not unchanged business producer fault. No Human lifecycle advancement.'};
}
