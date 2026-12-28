// Opt-in acceptance only. Use a disposable, root-owned engine with no bridge.
// Only framed HTTP bytes go to stdin. No project value enters engine arguments.
import assert from 'node:assert/strict';
import { execFileSync, fork } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { connect } from 'node:net';
import { request as httpRequest } from 'node:http';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { isolatedRun } from '../../../previews/web/src/isolated-run.ts';
import { bindRelay, currentEngine, isolatedInstance } from '../../../previews/web/src/isolated-instance.ts';

assert.equal(process.platform, 'win32');
const ticketMode=process.argv[2]==='--ticket-check';
const recovering=process.argv[2]==='--recover';
if (!ticketMode && !recovering) assert.equal(process.argv[2], '--host-check');
const root = process.env.SDABLE_TEST_WSL_DOCKER_ROOT;
assert.match(root, /^\/var\/tmp\/sdable-p20-[a-f0-9]{7,32}$/);
const wsl = (args, input) => execFileSync(join(process.env.SystemRoot, 'System32', 'wsl.exe'),
  ['-d', 'Ubuntu-24.04', '-u', 'root', '--exec', ...args],
  { windowsHide:true, timeout:15000, maxBuffer:8*1024*1024, input, stdio:['pipe','pipe','pipe'] });
assert.equal(wsl(['/usr/bin/stat','-c','%u:%a:%F',root]).toString().trim(), '0:700:directory');
let executions=0;
const docker = (args, input) => {
  if (args[0]==='exec') executions++;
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
  const state = mkdtempSync(join(tmpdir(),'sdable isolated '));
  const directory = join(state,'project');
  mkdirSync(directory);
  const owner = {directory,state};
  resources.push(owner);
  const marker = randomUUID();
  writeFileSync(join(directory,'input'),marker);
  mkdirSync(join(directory,'cgi-bin'));
  writeFileSync(join(directory,'cgi-bin','echo'), '#!/bin/sh\nprintf "Content-Type: application/octet-stream\\r\\nSet-Cookie: unsafe=1\\r\\n\\r\\n"\ntest -z "$HTTP_AUTHORIZATION" && cat\n');
  const plan = {image, generation:randomUUID(), source:wsl(['/usr/bin/wslpath','-u',directory]).toString().trim()};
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
  const [{port:actual,token}]=await once(child,'message',{signal:AbortSignal.timeout(5000)});
  const check=bindRelay(receipt,await sample(actual),child.pid);
  child.on('message', async request=>{
    if (request?.checked) return;
    try {
      assert.ok(Number.isSafeInteger(request.id));
      check(await sample(actual),receipt);
      const body=instance.exchange(request.input);
      check(await sample(actual),receipt);
      if (child.connected) child.send({id:request.id, body});
    } catch(error) {
      console.error('Probe rejected:',error.message);
      if (child.connected) child.send({id:request.id,body:null});
    }
  });
  return {port:actual,token,child,check,receipt};
}

// Authenticate the actual connection via the private child IPC before
// releasing a credential or a request body, even if the port has been reused.
async function send({port,check,receipt,child,token},path='/',body) {
  const socket=connect(port,'127.0.0.1');
  const signal=AbortSignal.timeout(20000);
  socket.on('error',()=>socket.destroy());
  try {
    await once(socket,'connect',{signal});
    check(await sample(port),receipt);
    const challenge=randomUUID();
    const confirmation=once(child,'message',{signal});
    child.send({check:challenge,port:socket.localPort});
    const [answer]=await confirmation;
    assert.equal(answer.checked,challenge);
    assert.equal(answer.owned,true);
    assert.ok(!socket.destroyed);
    const result=await new Promise((resolve,reject)=>{
      const headers={authorization:'Bearer '+token};
      if(body) Object.assign(headers,{'content-length':body.length,'content-type':'application/octet-stream',origin:'http://127.0.0.1:'+port});
      const req=httpRequest({hostname:'127.0.0.1',port,path,headers,method:body?'POST':'GET',signal,
        createConnection:()=>socket},res=>{
        const parts=[];
        res.on('error',reject);
        res.on('data',chunk=>parts.push(chunk));
        res.on('end',()=>resolve({status:res.statusCode,headers:res.headers,body:Buffer.concat(parts)}));
      });
      req.on('error',reject);
      req.end(body);
    });
    check(await sample(port),receipt);
    return result;
  } finally { socket.destroy(); }
}
async function read(binding,marker) {
  const response=await send(binding);
  assert.equal(response.status,marker ? 200 : 503);
  assert.equal(response.body.toString(),marker || '');
}

try {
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
    env:{SystemRoot:process.env.SystemRoot,TEMP:process.env.TEMP,USERPROFILE:process.env.USERPROFILE,SDABLE_TEST_WSL_DOCKER_ROOT:root},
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
        assert.deepEqual(readdirSync(directory).sort(),['cgi-bin','input']);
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
