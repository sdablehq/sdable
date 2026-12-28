// Explicit acceptance only. Run after linking the test Host. The workspace
// contains no project code and receives no Docker socket or user credentials.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { runComponent } from '@sdable/service-runtime/run-path';
import { observeResource, spawnRegistered, stopResource } from '@sdable/service-runtime/process-group';

assert.equal(process.platform,'win32');
assert.match(process.env.SDABLE_TEST_WSL_DOCKER_ROOT,/^\/var\/tmp\/sdable-p20-[a-f0-9]{7,32}$/);
const root=mkdtempSync(join(tmpdir(),'sdable isolation ticket '));
const workspace=join(root,'fixture');
const runDirectory=join(root,'attempts',runComponent('attempt::isolated'));
const resourceHostPath=resolve('target/debug/sdable-desktop.exe');
const worker=resolve('quality/fixtures/native/windows-isolated-web.mjs');
const logPath=join(runDirectory,'runtime.log');
let resourceContext;
try {
  mkdirSync(workspace);
  const scope={projectId:'fixture',serviceId:'isolated',attemptId:'attempt',runtimeRevision:1,
    runGeneration:randomUUID(),workspace,runDirectory,recordPath:join(runDirectory,'resource-owner.json')};
  const response=JSON.parse(execFileSync(resourceHostPath,['--sdable-resource-cli'],{
    input:JSON.stringify({protocolVersion:1,action:'prepare',scope}),timeout:15000,windowsHide:true,
  }));
  assert.equal(response.protocolVersion,1);
  assert.equal(response.result.generation,'1:'+scope.runGeneration);
  resourceContext={resourceHostPath,resourceTicket:response.result};
  const env=Object.fromEntries(['SystemRoot','TEMP','TMP','USERPROFILE','LOCALAPPDATA','SDABLE_TEST_WSL_DOCKER_ROOT']
    .map(key=>[key,process.env[key]]));
  env.SDABLE_TEST_RESOURCE_CONTEXT=JSON.stringify(resourceContext);
  await spawnRegistered(JSON.stringify([process.execPath,worker,'--ticket-check']),
    {cwd:workspace,logPath,env,resourceContext},()=>{});
  const deadline=Date.now()+90000;
  while (observeResource(resourceContext).members.length) {
    assert.ok(Date.now()<deadline,'Test worker did not settle');
    await pause(200);
  }
  assert.equal(readFileSync(join(workspace,'completed'),'utf8'),response.result.generation);
  console.log('Real Host prepare, registered Job, listener generation, stale ticket denial and isolated recovery passed');
} catch(error) {
  if (existsSync(logPath)) console.error(readFileSync(logPath,'utf8').slice(-1500));
  throw error;
} finally {
  if (resourceContext) assert.ok(stopResource(resourceContext));
  rmSync(root,{recursive:true,force:true,maxRetries:5});
}
