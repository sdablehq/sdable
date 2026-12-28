// Opt-in acceptance only. Use a disposable, root-owned engine with no bridge.
// Never pass through request paths, headers or body to the privileged client.
import assert from 'node:assert/strict';
import { execFileSync, fork } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { bindRelay, bindInstance, currentEngine, isolatedInstance, isolationOptions } from '../../../previews/web/src/isolated-instance.ts';

assert.equal(process.platform, 'win32');
const ticketMode=process.argv[2]==='--ticket-check';
if (!ticketMode) assert.equal(process.argv[2], '--host-check');
const root = process.env.SDABLE_TEST_WSL_DOCKER_ROOT;
assert.match(root, /^\/var\/tmp\/sdable-p20-[a-f0-9]{7,32}$/);
const wsl = (args, input) => execFileSync(join(process.env.SystemRoot, 'System32', 'wsl.exe'),
  ['-d', 'Ubuntu-24.04', '-u', 'root', '--exec', ...args],
  { windowsHide:true, timeout:15000, maxBuffer:256*1024, input, stdio:['pipe','pipe','pipe'] });
assert.equal(wsl(['/usr/bin/stat','-c','%u:%a:%F',root]).toString().trim(), '0:700:directory');
let executions=0;
const docker = (args, input) => {
  if (args[0]==='exec') executions++;
  return wsl([root+'/local/usr/bin/docker', '--host','unix://'+root+'/docker.sock', ...args],input);
};
const image='busybox@sha256:5b0da975d434fb4475a57a353c505122dffbe8b066b7414a3a4391e20bc41028';
const host = ticketMode ? null : createInterface({input:process.stdin})[Symbol.asyncIterator]();
const jobGeneration=randomUUID();
const context=ticketMode ? JSON.parse(process.env.SDABLE_TEST_RESOURCE_CONTEXT) : null;
const engine = currentEngine(docker);
const resources = [];
const bridges = [];

function start() {
  const state = mkdtempSync(join(tmpdir(),'sdable isolated '));
  const directory = join(state,'project');
  mkdirSync(directory);
  const owner = {directory,state};
  resources.push(owner);
  const marker = randomUUID();
  writeFileSync(join(directory,'input'),marker);
  const plan = {image, generation:randomUUID(), source:wsl(['/usr/bin/wslpath','-u',directory]).toString().trim()};
  owner.plan = plan;
  owner.marker = marker;
  const save = (name,value) => writeFileSync(join(state,name+'.json'),JSON.stringify(value),{flag:'wx',flush:true});
  save('intent',{plan,engine});
  const script = 'set -eu; test ! -e /var/run/docker.sock; test ! -e /data/index.html; ' +
    'touch /data/control; if touch /project/forbidden 2>/dev/null || touch /tmp/forbidden 2>/dev/null; then exit 19; fi; ' +
    'cat /project/input > /data/index.html; exec httpd -f -p 8080 -h /data';
  owner.pending = true;
  const id = docker(['create', ...isolationOptions(plan),'sh','-c',script]).toString().trim();
  assert.match(id,/^[a-f0-9]{64}$/);
  owner.id = id;
  save('created',{id,engine,generation:plan.generation});
  assert.equal(currentEngine(docker),engine);
  assert.equal(docker(['start',id]).toString().trim(),id);
  const receipt = bindInstance(docker,plan,engine,id);
  save('bound',receipt);
  owner.receipt = receipt;
  owner.pending = false;
  const interfaces = docker(['exec',id,'cat','/proc/net/dev']).toString().split('\n').slice(2).filter(Boolean);
  assert.deepEqual(interfaces.map(s=>s.split(':')[0].trim()), ['lo']);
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
    env:{SystemRoot:process.env.SystemRoot}, execArgv:[],
    stdio:['ignore','ignore','inherit','ipc'], windowsHide:true,
  });
  bridges.push(child);
  const [actual]=await once(child,'message',{signal:AbortSignal.timeout(5000)});
  const check=bindRelay(receipt,await sample(actual),child.pid);
  child.on('message', async request=>{
    try {
      assert.equal(request,'probe');
      check(await sample(actual),receipt);
      const page=instance.probe().toString();
      const [header,body]=page.split('\r\n\r\n');
      assert.match(header,/^HTTP\/1\.[01] 200 /);
      assert.match(body,/^[a-f0-9-]{36}$/);
      check(await sample(actual),receipt);
      child.send(body);
    } catch(error) {
      console.error('Probe rejected:',error.message);
      child.send(null);
    }
  });
  return {port:actual,child,check,receipt};
}

async function read({port,check,receipt},marker) {
  check(await sample(port),receipt);
  const response=await fetch('http://127.0.0.1:'+port,{redirect:'error',signal:AbortSignal.timeout(20000)});
  assert.equal(response.status,marker ? 200 : 503);
  assert.equal(await response.text(),marker || '');
  check(await sample(port),receipt);
}

try {
  const a=start(), b=start();
  const first=await bridge(a);
  const other=await bridge(b);
  await read(first,a.marker);
  await read(other,b.marker);
  for (const wrong of [{id:b.receipt.id},{engine:randomUUID()},{generation:randomUUID()},{started:b.receipt.started}]) {
    const impostor = isolatedInstance(docker,a.plan,{...a.receipt,...wrong});
    assert.throws(()=>impostor.probe(),/mismatch/);
    assert.throws(()=>impostor.remove(),/mismatch/);
  }
  const port=first.port;
  const dead=once(first.child,'exit');
  first.child.kill();
  await dead;
  const reused=await bridge(b,port);
  const replacement=await sample(port);
  assert.throws(()=>first.check(replacement,a.receipt),/mismatch/);
  assert.throws(()=>reused.check(replacement,a.receipt),/mismatch/);
  await read(reused,b.marker);
  docker(['kill',a.receipt.id]);
  const stale=await bridge(a);
  const before=executions;
  assert.throws(()=>a.instance.probe(),/identity or policy mismatch/);
  await read(stale,null);
  assert.equal(executions,before);
  const restored=isolatedInstance(docker,a.plan,JSON.parse(readFileSync(join(a.owner.state,'bound.json'),'utf8')));
  restored.remove();
  delete a.owner.id;
  await read(other,b.marker);
  b.instance.remove();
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
        assert.deepEqual(readdirSync(directory),['input']);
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
