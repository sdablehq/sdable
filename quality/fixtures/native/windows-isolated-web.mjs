// Opt-in acceptance only. Use a disposable, dedicated engine with no bridge.
// Only framed HTTP bytes go to stdin. No project value enters engine arguments.
import assert from 'node:assert/strict';
import { execFileSync, fork } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { registerRelay, relayRequest as send } from '../../../previews/web/src/isolated-client.ts';
import { realpathSync,mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname,join } from 'node:path';
import { createInterface } from 'node:readline';
import { windowsRootless } from '../../../previews/web/src/windows-rootless.ts';
import { isolatedRun } from '../../../previews/web/src/isolated-run.ts';
import {isolatedAdapter} from '../../../previews/web/src/isolated-adapter.ts';
import { isolatedService } from '../../../previews/web/src/isolated-service.ts';
import { prepareOfflineFixture } from './offline-project.mjs';
import { currentEngine, isolatedInstance } from '../../../previews/web/src/isolated-instance.ts';

assert.equal(process.platform, 'win32');
const ticketMode=process.argv[2]==='--ticket-check';
const recovering=process.argv[2]==='--recover';
if (!ticketMode && !recovering) assert.equal(process.argv[2], '--host-check');
const root = process.env.SDABLE_TEST_WSL_DOCKER_ROOT;
const distro=process.env.SDABLE_TEST_WSL_DISTRO;
const isolated=distro ? windowsRootless(distro) : null;
if (!isolated) assert.match(root, /^\/var\/tmp\/sdable-p20-[a-f0-9]{7,32}$/);
const wsl = (args, input) => execFileSync(join(process.env.SystemRoot, 'System32', 'wsl.exe'),
  ['-d', 'Ubuntu-24.04', '-u', 'root', '--exec', ...args],
  { windowsHide:true, timeout:15000, maxBuffer:8*1024*1024, input, stdio:['pipe','pipe','pipe'] });
if (!isolated) assert.equal(wsl(['/usr/bin/stat','-c','%u:%a:%F',root]).toString().trim(), '0:700:directory');
let executions=0;
const docker = (args, input) => {
  if (args[0]==='exec') executions++;
  if (isolated) return isolated.engine(args,input);
  return wsl([root+'/local/usr/bin/docker', '--host','unix://'+root+'/docker.sock', ...args],input);
};
const image='busybox@sha256:5b0da975d434fb4475a57a353c505122dffbe8b066b7414a3a4391e20bc41028';
const host = ticketMode || recovering ? null : createInterface({input:process.stdin})[Symbol.asyncIterator]();
const jobGeneration=randomUUID();
const context=ticketMode ? JSON.parse(process.env.SDABLE_TEST_RESOURCE_CONTEXT) : null;
const engine = currentEngine(docker);
const resources = [];
const bridges = [];

const helper=join(import.meta.dirname,'../../../target/debug/bundle-writer-lock.exe');
if (recovering) {
  const {state,plan}=JSON.parse(readFileSync(0,'utf8'));
  await isolatedRun(docker,state,plan,helper).recover();
  process.exit(0);
}
async function start() {
  const generation=randomUUID();
  const ledger=process.env.SDABLE_TEST_ISOLATION_LEDGER;
  const state=ledger ? join(ledger,'instance-'+generation) : mkdtempSync(join(tmpdir(),'sdable isolated '));
  if (ledger) mkdirSync(state);
  const directory = join(state,'project');
  mkdirSync(directory);
  const owner = {directory,state};
  resources.push(owner);
  const marker = randomUUID();
  writeFileSync(join(directory,'input'),marker);
  mkdirSync(join(directory,'cgi-bin'));
  writeFileSync(join(directory,'cgi-bin','echo'), '#!/bin/sh\nprintf "Content-Type: application/octet-stream\\r\\nSet-Cookie: unsafe=1\\r\\n\\r\\n"\ntest -z "$HTTP_AUTHORIZATION" && cat\n');
  const plan = {image, generation, source:isolated ? isolated.source(directory) : wsl(['/usr/bin/wslpath','-u',directory]).toString().trim()};
  owner.plan = plan;
  owner.marker = marker;
  const script = 'set -eu; test ! -e /var/run/docker.sock; test ! -e /data/index.html; ' +
    'touch /data/control; if touch /project/forbidden 2>/dev/null || touch /tmp/forbidden 2>/dev/null; then exit 19; fi; ' +
    'cat /project/input > /data/index.html; ln -s /project/cgi-bin /data/cgi-bin; trap "exit 0" TERM; httpd -f -p 8080 -h /data & wait';
  owner.pending = true;
  const receipt = await isolatedRun(docker,state,plan,helper).start(['sh','-c',script]);
  const {id}=receipt;
  owner.id=id;
  owner.receipt = receipt;
  owner.pending = false;
  const interfaces = docker(['exec',id,'cat','/proc/net/dev']).toString().split('\n').slice(2).filter(Boolean);
  assert.deepEqual(interfaces.map(s=>s.split(':')[0].trim()), ['lo']);
  if (isolated) {
    const limits=docker(['exec',id,'cat','/sys/fs/cgroup/memory.max','/sys/fs/cgroup/pids.max','/proc/self/uid_map']).toString();
    assert.equal(limits.split('\n')[0],String(64*1024*1024));
    assert.match(limits,/^\d+\n32\n\s*0\s+1000\s+1\s/);
  }
  const instance = isolatedInstance(docker,plan,receipt);
  return {receipt,plan,instance,marker,owner};
}

async function sample(port) {
  if (context) {
    const {listenerGeneration}=await import('@sdable/service-runtime/process-group');
    const record = { resourceContext:context };
    const actual = listenerGeneration(record,port);
    assert.ok(actual);
    assert.equal(actual.generation,context.resourceTicket.generation);
    if (!sample.rejectedStale) {
      const stale = {...context,resourceTicket:{...context.resourceTicket,generation:'1:'+randomUUID()}};
      assert.throws(()=>listenerGeneration({resourceContext:stale},port),/Preview resource generation mismatch/);
      sample.rejectedStale=true;
    }
    return {port,...actual};
  }
  console.log(JSON.stringify({port}));
  return { generation:jobGeneration,...JSON.parse((await host.next()).value) };
}

async function bridge({instance,receipt}, port=0) {
  const child=fork(join(import.meta.dirname,'windows-isolated-relay.mjs'), [String(port)], {
    env:{SystemRoot:process.env.SystemRoot}, execArgv:[], serialization:"advanced",
    stdio:['ignore','ignore','inherit','ipc'], windowsHide:true,
  });
  bridges.push(child);
  return registerRelay(child,instance,receipt,sample);
}

async function read(binding,marker) {
  const response=await send(binding);
  assert.equal(response.status,marker ? 200 : 503);
  assert.equal(response.body.toString(),marker || '');
}

try {
  if (isolated && ticketMode && process.env.SDABLE_TEST_CRASH_AFTER_BIND==='1') {
    const abandoned=await start();
    writeFileSync(join(process.cwd(),'bound'),abandoned.plan.generation,{flag:'wx',flush:true});
    process.exit(37); // The parent must reconcile the durable receipt without our finally block.
  }
  if (isolated && ticketMode) {
    const {verifyBrowser}=await import('./windows-isolated-browser.mjs');
    const workspace=realpathSync(process.cwd());
    const {marker,project}=prepareOfflineFixture(dirname(workspace));
    assert.equal(project.root,workspace);
    const service=isolatedService(isolated,process.env.SDABLE_TEST_ISOLATION_LEDGER,helper);
    const runDirectory=dirname(context.resourceTicket.recordPath);
    const owner={runDirectory,runtimeRoot:dirname(dirname(runDirectory)),runId:'attempt::isolated',workspace,resourceContext:context};
    const connect=()=>isolatedAdapter(service,project,owner,helper);
    const call=(action,extra={})=>connect().execute({...owner,action,protocolVersion:1,bundleId:'web',configuration:{kind:'web',execution:{kind:'windowsIsolated'}},...extra});
    await assert.rejects(call('start',{workspace:dirname(workspace)}),/authorization/);
    await assert.rejects(call('start',{resourceContext:{...context,resourceTicket:{...context.resourceTicket,generation:'1:'+randomUUID()}}}),/authorization/);
    await assert.rejects(call('start',{configuration:{kind:'web',execution:{kind:'native'}}}),/configuration/);
    assert.deepEqual(await call('query'),{status:'stopped'});
    assert.deepEqual(await call('start'),{status:'running'});
    await assert.rejects(call('start'),/already started/);
    assert.deepEqual(await call('refresh'),{status:'running'});
    const app=await connect().browserTarget();
    assert.ok(app);
    const relay=await bridge(app);
    await verifyBrowser({
      request:(path,body,type)=>send(relay,path,body,type),
      open:()=>app.instance.stream(isolated.stream),
      verify:app.instance.verify,
    },marker);
    assert.deepEqual(await call('stop'),{status:'stopped'});
    assert.deepEqual(await call('stop'),{status:'stopped'});
    assert.deepEqual(await call('query'),{status:'stopped'});
    await assert.rejects(connect().browserTarget(),/stopped/);
  }
  const a=await start(), b=await start();
  const first=await bridge(a);
  const other=await bridge(b);
  await read(first,a.marker);
  await read(other,b.marker);
  const url='http://127.0.0.1:'+first.port;
  const baseline=executions;
  assert.equal((await fetch(url,{signal:AbortSignal.timeout(4000)})).status,403);
  assert.equal((await send({...first,token:randomUUID()})).status,403);
  assert.equal(executions,baseline);
  const body=Buffer.from([0,32,13,10,255,64,123,125]);
  const echo=await send(first,'/cgi-bin/echo?rev=1',body);
  assert.equal(echo.status,200);
  assert.equal(echo.headers['set-cookie'],undefined);
  assert.deepEqual(echo.body,body);
  for (const wrong of [{id:b.receipt.id},{engine:randomUUID()},{generation:randomUUID()},{started:b.receipt.started}]) {
    const impostor = isolatedInstance(docker,a.plan,{...a.receipt,...wrong});
    assert.throws(()=>impostor.probe(),/mismatch/);
    assert.throws(()=>impostor.remove(),/mismatch/);
  }
  const changed=isolatedInstance(docker,a.plan,{...a.receipt,namespace:b.receipt.namespace});
  assert.notEqual(a.receipt.namespace,b.receipt.namespace);
  assert.throws(()=>changed.probe(),error=>error.status===73);
  assert.throws(()=>changed.remove(),error=>error.status===73);
  await read(first,a.marker);
  const port=first.port;
  const dead=once(first.child,'exit');
  first.child.kill();
  await dead;
  const reused=await bridge(b,port);
  const replacement=await sample(port);
  assert.throws(()=>first.check(replacement,a.receipt),/mismatch/);
  assert.throws(()=>reused.check(replacement,a.receipt),/mismatch/);
  const beforeReuse=executions;
  await assert.rejects(send(first),/mismatch/);
  assert.equal(executions,beforeReuse);
  await read(reused,b.marker);
  docker(['kill',a.receipt.id]);
  const stale=await bridge(a);
  const before=executions;
  assert.throws(()=>a.instance.probe(),/identity or policy mismatch/);
  await read(stale,null);
  assert.equal(executions,before);
  await assert.rejects(isolatedRun(docker,a.owner.state,b.plan,helper).recover(),/Mismatched/);
  execFileSync(process.execPath,[import.meta.filename,'--recover'],{
    input:JSON.stringify({state:a.owner.state,plan:a.plan}),timeout:20000,windowsHide:true,
    env:{SystemRoot:process.env.SystemRoot,TEMP:process.env.TEMP,USERPROFILE:process.env.USERPROFILE,SDABLE_TEST_WSL_DOCKER_ROOT:root,SDABLE_TEST_WSL_DISTRO:distro},
  });
  await isolatedRun(docker,a.owner.state,a.plan,helper).recover();
  delete a.owner.id;
  await read(other,b.marker);
  await isolatedRun(docker,b.owner.state,b.plan,helper).recover();
  delete b.owner.id;
  console.error('Verified Job listeners, two networkless instances, no cross-removal, port reuse, kill and receipt recovery');
} finally {
  process.stdin.destroy();
  for (const child of bridges) if (child.connected) child.disconnect();
  const failures=[];
  for (const {state,directory,id,plan,pending,receipt,marker} of resources) {
    try {
      if (pending) throw new Error('Unconfirmed create or start. Preserve recovery records at '+state);
      if (id) isolatedInstance(docker,plan,receipt).remove();
      if (plan) {
        assert.equal(currentEngine(docker),engine);
        assert.equal(docker(['ps','-aq','--no-trunc','--filter','label=com.sdable.preview.generation='+plan.generation]).toString().trim(),'');
        assert.deepEqual(readdirSync(directory).sort(), ['cgi-bin','input']);
        assert.equal(readFileSync(join(directory,'input'),'utf8'),marker);
      }
      rmSync(state,{recursive:true,force:true,maxRetries:3});
    } catch(error) { failures.push(new Error('Preserved test owner at '+state,{cause:error})); }
  }
  if (failures.length) throw new AggregateError(failures,'Isolation cleanup failed');
}
if (context) {
  assert.ok(sample.rejectedStale);
  writeFileSync(join(process.cwd(),'completed'),context.resourceTicket.generation,{flag:'wx'});
}
