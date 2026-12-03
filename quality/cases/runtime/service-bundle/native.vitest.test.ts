import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, mkdirSync, symlinkSync, rmSync, readFileSync, cpSync, existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { spawn } from 'node:child_process';
import { stageWebService } from '../../../../previews/web/scripts/composition.ts';
import { test as base } from '../../../fixtures/native/resource-host.ts';
import { once } from 'node:events';
import { stopResource } from '@sdable/service-runtime/process-group';
import type { ResourceContext } from '@sdable/service-runtime/resource-types';
import type { BundleRequest } from '@sdable/service-runtime/dispatcher';
import type { ServiceConfig } from '@sdable/service-runtime/configuration';

type NativeRequest = BundleRequest & {
  bundleId: 'web';
  workspace: string;
  runtimeRoot: string;
  runDirectory: string;
  runId: string;
  configuration: ServiceConfig;
  resourceContext: ResourceContext;
};
interface ServiceResult { state: 'starting' | 'ready' | 'stopping' | 'stopped'; endpoint: string | null }

const test = base
  .extend('bundleTemplate', { scope: 'file' }, async ({}, { onCleanup }) => {
    const directory = mkdtempSync(join(tmpdir(), 'sdable-web-bundle-template-'));
    onCleanup(() => rmSync(directory, { recursive: true, force: true }));
    await stageWebService(directory, { sourceRoot: resolve('.') });
    return directory;
  })
  .extend('call', async ({ bundleTemplate }) =>
    (request: NativeRequest, env: NodeJS.ProcessEnv) => call(bundleTemplate, request, env));


async function call(bundleTemplate: string, request: NativeRequest, env: NodeJS.ProcessEnv): Promise<ServiceResult> {
  const bundle = join(request.workspace, 'bundle', 'service-bundle');
  if (!existsSync(bundle)) {
    cpSync(bundleTemplate, join(request.workspace, 'bundle'), { recursive: true });
    cpSync(process.env.SDABLE_TEST_BUNDLE_WRITER_LOCK ?? join(resolve(process.env.CARGO_TARGET_DIR ?? 'target'), 'debug/bundle-writer-lock'), join(bundle, 'bundle-writer-lock'));
  }
  const entry = join(bundle, 'entry.mjs');
  const child=spawn(process.execPath,[entry],{env,stdio:['pipe','pipe','pipe']});let stdout='',stderr='';
  child.stdout.on('data',(chunk: Buffer)=>stdout+=chunk.toString());child.stderr.on('data',(chunk: Buffer)=>stderr+=chunk.toString());child.stdin.end(JSON.stringify(request));
  const [code] = await once(child, 'close');
  const envelope: { result?: ServiceResult; error?: string } = JSON.parse(stdout);
  if(code!==0)throw new Error(envelope.error ?? stderr);
  assert.ok(envelope.result);
  return envelope.result;
}
test('Bundle native start and query use one Host ticket across callers; retry needs a new generation', { timeout: 600_000 }, async({ preparedResource, call })=>{
  const root=mkdtempSync(join(tmpdir(),'bundle-native-'));let request: NativeRequest | undefined;const env={...process.env,ZDOTDIR:root,PATH:'/usr/bin:/bin:/usr/sbin:/sbin'};
  try {
    mkdirSync(join(root,'tools'));symlinkSync(process.execPath,join(root,'tools','node'));
    writeFileSync(join(root,'.zshrc'),`nvm() { export PATH='${root}/tools':$PATH; }\n`);
    writeFileSync(join(root,'server.mjs'),`import http from 'node:http'; http.createServer((req,res)=>res.end(process.env.FROM_SETUP+'|'+process.env.FROM_DOTENV)).listen(Number(process.env.PORT),'127.0.0.1');`);
    const { runDirectory, context } = preparedResource(root, root, 'test', 'web');
    request={protocolVersion:1,bundleId:'web',action:'start',serviceId:'web',runId:'test::web',workspace:root,runtimeRoot:root,runDirectory,resourceContext:context,configuration:{kind:'web',execution:{kind:'hostProcess'},workingDirectory:'.',setup:'nvm use; export FROM_SETUP=preserved',start:'node server.mjs',environment:'FROM_DOTENV=from-config',port:3000,readiness:{kind:'http',path:'/'},timeoutSeconds:10}};
    const first=await call(request,env);assert.equal(first.state,'ready');assert.ok(first.endpoint);assert.equal(await(await fetch(first.endpoint)).text(),'preserved|from-config');
    const observationPath = join(runDirectory,'observation.json');
    const stored=JSON.parse(readFileSync(observationPath,'utf8'));const state: ServiceResult & { supervisorPid: number; resourceContext: ResourceContext }=stored.data;
    assert.equal(stored.kind,'runtime.service-observation');assert.equal(stored.owner.instanceKey,request.runId);
    assert.deepEqual(state.resourceContext,context);
    const again=await call(request,env);assert.equal(again.endpoint,first.endpoint);assert.equal(JSON.parse(readFileSync(observationPath,'utf8')).data.supervisorPid,state.supervisorPid);
    assert.equal((await call({...request,action:'query'},env)).state,'ready');
    assert.equal(stopResource(context),true);
    assert.equal((await call({...request,action:'query'},env)).state,'stopped');
    await assert.rejects(call(request,env),/not prepared/);
    const next = preparedResource(root, root, 'test', 'web');
    request = {...request,resourceContext:next.context};
    writeFileSync(observationPath, JSON.stringify(state));
    await assert.rejects(call({...request,action:'query'},env), /managed envelope is missing/);
    assert.deepEqual(JSON.parse(readFileSync(observationPath, 'utf8')), state);
  }finally{if(request)stopResource(request.resourceContext);rmSync(root,{recursive:true,force:true});}
});

const failures: Array<[phase: string, setup: string, start: string]> = [['setup','exit 23','touch incorrectly-started'],['start',':','exit 17']];
for (const [phase, setup, start] of failures) {
 test(`Bundle ${phase} failure retains exact stage, stops resources, and permits explicit retry`, { timeout: 60_000 }, async({ preparedResource, call })=>{
  const root=mkdtempSync(join(tmpdir(),'bundle-failure-'));const env={...process.env,ZDOTDIR:root,PATH:'/usr/bin:/bin:/usr/sbin:/sbin'};let request: NativeRequest | undefined;
  try {
   const { runDirectory, context } = preparedResource(root, root, 'failure', 'backend');
   request={protocolVersion:1,bundleId:'web',action:'start',serviceId:'backend',runId:'failure::backend',workspace:root,runtimeRoot:root,runDirectory,resourceContext:context,configuration:{kind:'backend',execution:{kind:'hostProcess'},workingDirectory:'.',setup,start,environment:'',port:4000,readiness:{kind:'http',path:'/'},timeoutSeconds:5}};
   await assert.rejects(call(request,env),new RegExp(`SDABLE_SERVICE_PHASE:${phase}`));
   assert.equal((await call({...request,action:'query'},env)).state,'stopped');
   assert.equal(readFileSync(join(runDirectory,'phase'),'utf8'),phase);
   await assert.rejects(call(request,env),/not prepared/);
   const next = preparedResource(root, root, 'failure', 'backend');
   request = {...request,resourceContext:next.context};
   await assert.rejects(call(request,env),new RegExp(`SDABLE_SERVICE_PHASE:${phase}`));
   assert.equal((await call({...request,action:'query'},env)).state,'stopped');
  }finally{if(request)stopResource(request.resourceContext);rmSync(root,{recursive:true,force:true});}
 });
}
