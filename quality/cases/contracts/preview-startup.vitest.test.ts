import { repositoryPath, repositoryRoot } from "../../config/test-paths.ts";
import { stageCuaFixture } from "../../fixtures/native/stage-cua-fixture.ts";
import assert from 'node:assert/strict';
import { beforeAll, afterAll, vi } from 'vitest';
import { mkdtempSync, realpathSync, writeFileSync, readFileSync, existsSync, rmSync, openSync, closeSync, mkdirSync, cpSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, dirname } from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { randomBytes } from 'node:crypto';
import { spawnRegistered, stopProcessGroup, groupMembers, stopResource, observeResource } from '@sdable/service-runtime/process-group';
import { stagePreviewTauriRuntime } from '../../../previews/tauri/scripts/stage-preview-tauri.ts';
import type { ProcessGroupRecord } from '@sdable/service-runtime/process-group';
import { openObservation, replaceObservation, TAURI_OBSERVATION, type TauriObservation } from '@sdable/service-runtime/observation';
import { previewObservationSource, type PreviewObservationSource } from '../../../previews/tauri/src/observation-source.ts';
import { required } from '../../fixtures/assertions.ts';
import { test, type PrepareResource } from '../../fixtures/native/resource-host.ts';

interface PreviewFixture { root: string; log: number; dispose(): void }
interface ProviderRequest { runtimeRoot: string; instanceKey: string; [key: string]: unknown }
interface ProviderResult { code: number | null; stdout: string; stderr: string }

let identityRoot: string | undefined;
beforeAll(async () => {
  identityRoot = mkdtempSync(join(tmpdir(), 'sdable-native-identity-'));
  const build = spawnSync('/usr/bin/swiftc', [repositoryPath('previews/tauri/native/Sources/ProcessPath/main.swift'), '-o', join(identityRoot, 'process-path')], { encoding: 'utf8' });
  assert.equal(build.status, 0, build.stderr);
  if (!process.env.SDABLE_TEST_BUNDLE_WRITER_LOCK) {
    const writer = spawnSync('cargo', ['build', '-p', 'sdable-core', '--bin', 'bundle-writer-lock'], { encoding: 'utf8' });
    assert.equal(writer.status, 0, writer.stderr);
  }
  const integration = spawnSync('cargo', ['build', '-p', 'sdable-tauri-preview-integration'], { encoding: 'utf8' });
  assert.equal(integration.status, 0, integration.stderr);
  const runtime = join(identityRoot, 'runtime');
  await stagePreviewTauriRuntime(runtime, { sourceRoot: repositoryRoot });
  const directory = join(runtime, 'preview-tauri');
  cpSync(join(identityRoot, 'process-path'), join(directory, 'process-path'));
  cpSync(join(resolve(process.env.CARGO_TARGET_DIR ?? 'target'), 'debug/sdable-tauri-preview-integration'), join(directory, 'integration'));
  cpSync(process.env.SDABLE_TEST_BUNDLE_WRITER_LOCK ?? join(resolve(process.env.CARGO_TARGET_DIR ?? 'target'), 'debug/bundle-writer-lock'), join(runtime, 'service-bundle/bundle-writer-lock'));
  cpSync(repositoryPath('packages/preview-contracts/src/native-tools.json'), join(directory, 'native-tools.json'));
  await stageCuaFixture(directory);
});
afterAll(() => { if (identityRoot) rmSync(identityRoot, { recursive: true, force: true }); });

const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;
const observation = (source: PreviewObservationSource) => openObservation<TauriObservation>(source.path, TAURI_OBSERVATION, source.instanceKey);
const readProcess = (source: PreviewObservationSource): TauriObservation => observation(source).snapshot().data;
function writeCurrentProcess(source: PreviewObservationSource, data: TauriObservation) {
  replaceObservation(observation(source), data);
}
function fixture(): PreviewFixture {
  const root=mkdtempSync(join(tmpdir(),'sdable-preview-process-'));
  const log=openSync(join(root,'log'),'a');
  return {root,log,dispose(){closeSync(log);rmSync(root,{recursive:true,force:true});}};
}

async function spawnFixture(preparedResource: PrepareResource, command: string, options: { cwd: string; log: number }, register: (record: ProcessGroupRecord) => void) {
  const attempt = `process-${randomBytes(8).toString('hex')}`;
  const { runDirectory, context } = preparedResource(options.cwd, options.cwd, attempt, 'service');
  return spawnRegistered(command, {
    cwd: options.cwd, env: process.env, logPath: join(runDirectory, 'runtime.log'), resourceContext: context,
  }, register);
}

test('failed Bundle observation publication retains its error and closes the Host resource', { timeout: 60_000 }, async({ preparedResource })=>{
  const f=fixture(); let record: ProcessGroupRecord | undefined;
  try {
    await assert.rejects(spawnFixture(preparedResource, 'true',{cwd:f.root,log:f.log},r=>{record=r;throw new Error('persist failed');}),/persist failed/);
    assert.equal(observeResource(required(record).resourceContext).phase,'stopped');
    assert.equal(groupMembers(required(record)).length,0);
    const launched=await spawnFixture(preparedResource, `exec ${quote(process.execPath)} -e 'setInterval(()=>{},1000)'`,{cwd:f.root,log:f.log},r=>{record=r;});
    assert.ok(groupMembers(launched.record).length>0);
    await stopProcessGroup(launched.record);
    assert.equal(groupMembers(required(record)).length,0);
  } finally { if(record) await stopProcessGroup(record);f.dispose(); }
});

test('stop kills TERM-resistant descendants after their leader exits',async({ preparedResource })=>{
  const f=fixture(); let record: ProcessGroupRecord | undefined;
  const marker=join(f.root,'ready');
  const child=join(f.root,'child.mjs');
  writeFileSync(child,`import {writeFileSync} from 'node:fs'; process.on('SIGTERM',()=>{}); writeFileSync(${JSON.stringify(marker)},String(process.pid));setInterval(()=>{},1000);`);
  const leader=join(f.root,'leader.mjs');
  writeFileSync(leader,`import {spawn} from 'node:child_process';spawn(process.execPath,[${JSON.stringify(child)}],{stdio:'ignore'});setInterval(()=>{},1000);`);
  try {
    ({record}=await spawnFixture(preparedResource, `exec ${quote(process.execPath)} ${quote(leader)}`,{cwd:f.root,log:f.log},()=>{}));
    await vi.waitUntil(()=>existsSync(marker), { timeout: 5_000, interval: 25 });
    assert.ok(groupMembers(record).length>=2);
    await stopProcessGroup(record,{termMs:100,killMs:3000});
    assert.equal(groupMembers(record).length,0);
  } finally { if(record) await stopProcessGroup(record);f.dispose(); }
});

test('identity mismatch fails closed without killing the actual process',async({ preparedResource })=>{
  const f=fixture();let record: ProcessGroupRecord | undefined;
  try {
    ({record}=await spawnFixture(preparedResource, `exec ${quote(process.execPath)} -e 'setInterval(()=>{},1000)'`,{cwd:f.root,log:f.log},()=>{}));
    await assert.rejects(stopProcessGroup({...record,resourceContext:{...record.resourceContext,resourceTicket:{...record.resourceContext.resourceTicket,generation:'different'}}}),/generation mismatch/);
    assert.ok(groupMembers(record).length>0);
  } finally {if(record)await stopProcessGroup(record);f.dispose();}
});

async function providerCall(provider: string, action: string, request: ProviderRequest) {
  const child=spawn(process.execPath,[provider,action],{env:{...process.env,ZDOTDIR:dirname(dirname(provider))},stdio:['pipe','pipe','pipe']});
  let stdout='',stderr='';child.stdout.on('data',x=>stdout+=x);child.stderr.on('data',x=>stderr+=x);
  child.stdin.end(JSON.stringify({...request,nativeDriverSocket:request.runtimeRoot}));
  const done=once(child,'exit').then(([code])=>({code,stdout,stderr}));
  return {child,done};
}
async function providerFixture(f: PreviewFixture, imported = false) {
  const directory=join(f.root,'preview-tauri');
  const provider=join(directory,'provider.mjs');
  cpSync(join(required(identityRoot), 'runtime'), f.root, { recursive: true });
  if (!imported) return provider;
  const entry = join(f.root, 'service-bundle', 'provider-test-entry.mjs');
  writeFileSync(entry, `import { execute } from '../preview-tauri/provider.mjs';
const chunks = []; for await (const chunk of process.stdin) chunks.push(chunk);
const result = await execute(process.argv[2], JSON.parse(Buffer.concat(chunks).toString('utf8')));
process.stdout.write(JSON.stringify({ protocolVersion: 1, result }));
`);
  return entry;
}
function request(preparedResource: PrepareResource, f: PreviewFixture, seconds: number, attemptId = 'trial') {
  const { context } = preparedResource(f.root, f.root, attemptId, 'tauri');
  return {runtimeRoot:f.root,instanceKey:`${attemptId}::tauri`,worktreePath:f.root,workingDirectory:'.',startCommand:`${quote(process.execPath)} -e 'setInterval(()=>{},1000)'`,environment:{},timeoutSeconds:seconds,webdriverPort:1,frontendPort:2,windowTitle:'test',resourceContext:context};
}

test('provider timeout settles its Host resource; a new generation can retry',async({ preparedResource })=>{
  const f=fixture();const provider=await providerFixture(f, true);const req=request(preparedResource, f,0.2);const state=previewObservationSource({ runtimeRoot: f.root, instanceKey: 'trial::tauri' });let record: TauriObservation | undefined;let active=req;
  try {
    const running=await providerCall(provider,'start',req);
    await vi.waitUntil(()=>existsSync(state.path), { timeout: 5_000, interval: 25 });record=readProcess(state);
    const result=await running.done;
    assert.notEqual(result.code,0);assert.match(result.stderr,/did not become ready/);
    assert.equal(groupMembers(record).length,0);assert.equal(observeResource(req.resourceContext).phase,'stopped');
    active=request(preparedResource, f,0.2);
    await assert.rejects(stopProcessGroup(record),/generation mismatch/);
    const retry=await providerCall(provider,'start',active);const retried=await retry.done;
    assert.match(retried.stderr,/did not become ready/);assert.doesNotMatch(retried.stderr,/already running/);
  }finally{stopResource(active.resourceContext);f.dispose();}
});

test('provider termination before Ready remains recoverable by Host stop',async({ preparedResource })=>{
  const f=fixture();const provider=await providerFixture(f, true);const req=request(preparedResource, f,30);const state=previewObservationSource({ runtimeRoot: f.root, instanceKey: 'trial::tauri' });let record: TauriObservation | undefined;let running: Awaited<ReturnType<typeof providerCall>> | undefined;
  try {
    const launched=join(f.root,'launched');req.startCommand=`touch ${quote(launched)}; ${req.startCommand}`;
    running=await providerCall(provider,'start',req);
    await vi.waitUntil(()=>existsSync(state.path), { timeout: 5_000, interval: 25 });record=readProcess(state);
    await vi.waitUntil(()=>existsSync(launched), { timeout: 5_000, interval: 25 });
    running.child.kill('SIGKILL');await running.done;
    assert.ok(groupMembers(record).length>0);
    const rejected=await providerCall(provider,'stop',req);assert.notEqual((await rejected.done).code,0);
    assert.equal(stopResource(req.resourceContext),true);
    assert.equal(groupMembers(record).length,0);assert.equal(observeResource(req.resourceContext).phase,'stopped');
  }finally{running?.child.kill('SIGKILL');if(record)await stopProcessGroup(record);f.dispose();}
});

test('successful provider startup is registered, ready, and Host-stoppable',async({ preparedResource })=>{
  const f=fixture();const provider=await providerFixture(f, true);const state=previewObservationSource({ runtimeRoot: f.root, instanceKey: 'trial::tauri' });let record: TauriObservation | undefined;
  const serverModule=join(f.root,'fake.ts');
  cpSync(repositoryPath('quality/fixtures/native/fake-tauri-webdriver.ts'), serverModule);
  const {createServer}=await import('node:net');const reserve=createServer();reserve.listen(0,'127.0.0.1');await once(reserve,'listening');const address=required(reserve.address());if(typeof address==='string')assert.fail('Expected TCP address');const port=address.port;await reserve[Symbol.asyncDispose]();
  const req={...request(preparedResource, f,5),webdriverPort:port,startCommand:`${quote(process.execPath)} ${quote(serverModule)} --port-env`};
  try {
    const launched=await providerCall(provider,'start',req);const result=await launched.done;
    assert.equal(result.code,0,result.stderr);record=readProcess(state);
    assert.equal(JSON.parse(result.stdout).result.endpoint,`http://127.0.0.1:${port}`);assert.ok(record.supervisorStartedAt);assert.ok(groupMembers(record).length);
    assert.equal(record.executablePath, process.execPath); assert.equal('applicationBinaryPath' in record, false);
    const rejected=await providerCall(provider,'remove',req);assert.notEqual((await rejected.done).code,0);
    assert.equal(stopResource(req.resourceContext),true);assert.equal(groupMembers(record).length,0);
  }finally{if(existsSync(state.path))record=readProcess(state);if(record)await stopProcessGroup(record);f.dispose();}
});

test('generated Tauri identity is instance-specific and leaves source intact',async({ preparedResource })=>{
  const f=fixture();const provider=await providerFixture(f);const config=join(f.root,'src-tauri','tauri.conf.json');
  mkdirSync(join(f.root,'src-tauri'));const source=JSON.stringify({identifier:'com.example.host',build:{beforeBuildCommand:'unused'}});writeFileSync(config,source);
  writeFileSync(join(f.root, 'package.json'), '{}');
  const environmentFile = join(f.root, 'application-environment.json');
  const script=join(f.root,'app.mjs');writeFileSync(script,`import { writeFileSync } from 'node:fs';
writeFileSync(${JSON.stringify(environmentFile)}, JSON.stringify({ application: process.env.TAURI_APP_PATH, frontend: process.env.TAURI_FRONTEND_PATH }));
setInterval(()=>{},1000);`);
  try {
    const identifiers=[];
    for(const instanceKey of ['one','two']) {
      const req={...request(preparedResource, f,2,instanceKey),startCommand:`${quote(process.execPath)} ${quote(script)} tauri dev`};
      const running=await providerCall(provider,'start',req);const result=await running.done;
      assert.match(result.stderr, /did not become ready/, result.stderr);
      const override=JSON.parse(readFileSync(join(f.root,'attempts',`${instanceKey}::tauri`,'tauri.preview.conf.json'),'utf8'));identifiers.push(override.identifier);
      assert.notEqual(override.identifier,'com.example.host');assert.equal(override.build.devUrl,null);
      assert.deepEqual(override.build.beforeDevCommand,{script:'unused',wait:true});
      assert.deepEqual(JSON.parse(readFileSync(environmentFile, 'utf8')), {
        application: realpathSync(join(f.root, 'src-tauri')), frontend: realpathSync(f.root),
      });
    }
    assert.notEqual(required(identifiers[0]),required(identifiers[1]));assert.equal(readFileSync(config,'utf8'),source);
  }finally{f.dispose();}
});

test('dev watcher replacement becomes preparing then binds new PID and discards old session', { timeout: 60_000 }, async({ preparedResource })=>{
  const f=fixture(); const provider=await providerFixture(f); let record: TauriObservation | undefined;
  const state=previewObservationSource({ runtimeRoot: f.root, instanceKey: 'trial::tauri' });
  const server=join(f.root,'fake.ts');
  cpSync(repositoryPath('quality/fixtures/native/fake-tauri-webdriver.ts'), server);
  const {createServer}=await import('node:net'); const socket=createServer(); socket.listen(0,'127.0.0.1'); await once(socket,'listening'); const address=required(socket.address()); if(typeof address==='string')assert.fail('Expected TCP address'); const port=address.port; await socket[Symbol.asyncDispose]();
  const supervisor=join(f.root,'watch.sh');
  const firstBinary = join(f.root, 'first application');
  const nextBinary = join(f.root, 'replacement application');
  cpSync(process.execPath, firstBinary); cpSync(process.execPath, nextBinary);
  const selected = join(f.root, 'selected'); writeFileSync(selected, firstBinary);
  writeFileSync(supervisor,`while true; do "$(cat ${quote(selected)})" ${quote(server)} --port-env; sleep 2; done\n`);
  const req={...request(preparedResource, f,5),webdriverPort:port,startCommand:`/bin/sh ${quote(supervisor)}`};
  const base={runtimeRoot:f.root,instanceKey:'trial::tauri',resourceContext:req.resourceContext};
  try {
    const started=await providerCall(provider,'start',req); const result=await started.done; assert.equal(result.code,0,result.stderr);
    record=readProcess(state); const old=required(record.pid);
    writeCurrentProcess(state,{...record,computerSessionId:'obsolete-session',humanVisible:true});
    assert.equal(record.executablePath, realpathSync(firstBinary));
    writeFileSync(selected, nextBinary);
    process.kill(old,'SIGTERM');
    await vi.waitUntil(() => !groupMembers(record!).some(member => member.pid === old), { timeout: 5_000, interval: 25 });
    const restarting=await (await providerCall(provider,'refresh',base)).done;
    assert.equal(restarting.code,0,restarting.stderr); assert.equal(JSON.parse(restarting.stdout).result.observations[0].health,'webdriver-preparing');
    assert.equal(readProcess(state).pid,null); assert.ok(!readProcess(state).computerSessionId);
    let refreshed: ProviderResult | undefined;
    await vi.waitUntil(async () => {
      refreshed = await (await providerCall(provider, 'refresh', base)).done;
      return refreshed.code !== 0 || JSON.parse(refreshed.stdout).result.nativeSurfaceRef;
    }, { timeout: 5_000, interval: 150 });
    assert.equal(required(refreshed).code,0,required(refreshed).stderr); const current=readProcess(state);
    assert.equal(current.executablePath, realpathSync(nextBinary));
    assert.notEqual(current.pid,old); assert.equal(JSON.parse(required(refreshed).stdout).result.nativeSurfaceRef,`pid:${current.pid}`);
    assert.ok(!current.computerSessionId); assert.ok(!current.restartingAtMs);
    process.kill(required(current.pid),'SIGTERM');
    await vi.waitUntil(() => !groupMembers(current).some(member => member.pid === current.pid), { timeout: 5_000, interval: 25 });
    writeCurrentProcess(state,{...current,restartingAtMs:Date.now()-6000});
    const expired=await (await providerCall(provider,'refresh',base)).done;
    assert.notEqual(expired.code,0); assert.match(expired.stderr,/did not recover within 5s/);
    await stopProcessGroup(record);
    const exited=await (await providerCall(provider,'refresh',base)).done;
    assert.equal(JSON.parse(exited.stdout).result.observations[0].state,'exited');
  }finally{if(record)await stopProcessGroup(record);f.dispose();}
});

 test('startup failure retains its cause before a long crash stack',async({ preparedResource })=>{
  const f=fixture();const provider=await providerFixture(f);const script=join(f.root,'crash.mjs');
  writeFileSync(script,`console.error('original startup cause');for(let i=0;i<120;i++)console.error('stack frame '+i);process.exit(1);`);
  try {
    const run=await providerCall(provider,'start',{...request(preparedResource, f,5),startCommand:`${quote(process.execPath)} ${quote(script)}`});
    const result=await run.done;assert.notEqual(result.code,0);assert.match(result.stderr,/original startup cause/);assert.match(result.stderr,/stack frame 119/);
  }finally{f.dispose();}
});

test('native capture keeps the same target when optional Webview diagnostics fail', { timeout: 60_000 }, async ({ preparedResource }) => {
  const f = fixture(); const provider = await providerFixture(f); let record: TauriObservation | undefined;
  const state = previewObservationSource({ runtimeRoot: f.root, instanceKey: 'trial::tauri' });
  const serverModule = join(f.root, 'fake.ts');
  cpSync(repositoryPath('quality/fixtures/native/fake-tauri-webdriver.ts'), serverModule);
  const { createServer } = await import('node:net'); const socket = createServer();
  socket.listen(0, '127.0.0.1'); await once(socket, 'listening'); const address = required(socket.address()); if(typeof address==='string')assert.fail('Expected TCP address'); const port = address.port;
  await socket[Symbol.asyncDispose]();
  const req = { ...request(preparedResource, f, 5), webdriverPort: port,
    startCommand: `${quote(process.execPath)} ${quote(serverModule)} --port-env state` };
  try {
    const started = await (await providerCall(provider, 'start', req)).done;
    assert.equal(started.code, 0, started.stderr); record = readProcess(state);
    const outputPath = join(f.root, 'capture.png');
    const captured = await (await providerCall(provider, 'capture', { ...req, outputPath, includeWindowState: true })).done;
    assert.equal(captured.code, 0, captured.stderr);
    const observation = JSON.parse(captured.stdout).result;
    assert.equal(observation.targetObservation.pid, record.pid);
    assert.equal(observation.targetObservation.windowId, 42);
    assert.equal(observation.url, `tauri://pid/${record.pid}/window/42`);
    assert.match(observation.windowStateError, /state observation is invalid/);
    assert.equal(observation.webviewWindowState, undefined);
    assert.equal(readFileSync(outputPath).readUInt32BE(16),10);
    const module = await import(provider);
    const scope = await module.execute('nativeScope',req);
    const pid = required(record.pid);
    const args = {pid,window_id:42,text:'exact 中文',delivery_mode:'foreground'};
    const raw = {content:[{type:'text',text:'native'}],structuredContent:{effect:'unverifiable'},_meta:{trace:42}};
    let calls=0;
    const dispatch={raw:async(name: string,actual: unknown)=>{calls++;assert.equal(name,'type_text');assert.strictEqual(actual,args);return raw;}};
    const nativeRequest={...req,name:'type_text',arguments:args,nativeScope:scope,controlLease:'lease-one'};
    assert.strictEqual(await module.execute('nativeTool',nativeRequest,dispatch),raw);
    await assert.rejects(module.execute('nativeTool',{...nativeRequest,nativeScope:{...scope,startedAt:'reused PID'}},dispatch),/generation changed/);
    await assert.rejects(module.execute('nativeTool',{...nativeRequest,arguments:{...args,pid:pid+1}},dispatch),/outside.*process/);
    assert.equal(calls,1,'rejected targets do not dispatch');
    assert.equal(readProcess(state).foregroundLease,'lease-one');
    await module.execute('releaseComputer',{...req,controlLease:'lease-one'});
    assert.equal(readProcess(state).foregroundLease,null);
    writeFileSync(join(f.root,'driver-test.json'),JSON.stringify({fail:true}));
    const interrupted = await (await providerCall(provider, 'computer', {
      ...req, outputPath, action: 'click', inputMode: 'foreground', controlLease: 'lease-one'
    })).done;
    assert.notEqual(interrupted.code, 0);
    assert.match(interrupted.stderr, /Retired native action/);
    const denied = await (await providerCall(provider, 'computer', {
      ...req, outputPath, action: 'screenshot', controlLease: 'lease-one'
    })).done;
    assert.notEqual(denied.code, 0);
    assert.match(denied.stderr, /fixture driver failure/);

  } finally { if (record) await stopProcessGroup(record); f.dispose(); }
});

test('provider rejects a foreign ready endpoint and cleans only its own process group', { timeout: 60_000 }, async ({ preparedResource }) => {
  const f = fixture(); const provider = await providerFixture(f); let record: TauriObservation | undefined;
  const state = previewObservationSource({ runtimeRoot: f.root, instanceKey: 'trial::tauri' });
  const external = spawn(process.execPath, ['-e', `const s=require('http').createServer((q,r)=>r.end('ok'));s.listen(0,'127.0.0.1',()=>console.log(s.address().port));`], { stdio: ['ignore', 'pipe', 'inherit'] });
  try {
    const [output] = await once(external.stdout, 'data'); const port = Number(String(output).trim());
    const req = { ...request(preparedResource, f, 5), webdriverPort: port };
    const running = await providerCall(provider, 'start', req);
    await vi.waitUntil(() => existsSync(state.path), { timeout: 5_000, interval: 25 }); record = readProcess(state);
    const result = await running.done;
    assert.notEqual(result.code, 0); assert.match(result.stderr, /outside the managed process group/);
    assert.equal(groupMembers(record).length, 0); assert.equal(observeResource(req.resourceContext).phase, 'stopped');
    assert.equal((await fetch(`http://127.0.0.1:${port}`)).status, 200);
  } finally {
    external.kill(); await once(external, 'exit');
    if (record) await stopProcessGroup(record); f.dispose();
  }
});
