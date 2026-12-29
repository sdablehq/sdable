import assert from 'node:assert/strict';
import {spawn,spawnSync} from 'node:child_process';
import {mkdtempSync,mkdirSync,writeFileSync,realpathSync,existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join,resolve} from 'node:path';
import {createServer} from 'node:http';
import {once} from 'node:events';
import { randomBytes } from 'node:crypto';
import { test } from '../../fixtures/native/resource-host.ts';
import { spawnRegistered, stopResource } from '@sdable/service-runtime/process-group';

test('real Claude ACP operates a managed native form through persistent Cua', {
  skip:!process.env.SDABLE_NATIVE_SEQUENCE_TEST || (process.env.SDABLE_NATIVE_CASE !== 'agent' && process.env.SDABLE_NATIVE_CASE !== 'agent-directory'),
  timeout: 300_000,
},async ({ preparedResource, onTestFinished })=>{
  for(const name of ['SDABLE_NATIVE_CUA_SOCKET','SDABLE_NATIVE_CUA_PID','SDABLE_NATIVE_AGENT_TEST_BINARY','SDABLE_CLAUDE_ACP_CONNECTOR','SDABLE_CLAUDE_EXECUTABLE']) assert.ok(process.env[name],`${name} required`);
  const agentBinary = process.env.SDABLE_NATIVE_AGENT_TEST_BINARY;
  assert.ok(agentBinary);
  const root=realpathSync(mkdtempSync(join(tmpdir(),'sdable-cua-agent-')));
  console.log('Native Agent artifacts:',root);
  const directoryCase=process.env.SDABLE_NATIVE_CASE==='agent-directory';
  mkdirSync(join(root,'目录 🧪 with spaces'));
  const executable=join(root,'fixture');
  const compiled=spawnSync('swiftc',['quality/fixtures/native/native-directory-picker.swift','-o',executable],{encoding:'utf8'});
  assert.equal(compiled.status,0,compiled.stderr);
  const runId='agent::native';
  const { runDirectory, context } = preparedResource(root, root, 'agent', 'native');
  const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;
  const command = `exec ${quote(executable)} ${quote(join(root,'receipt.json'))}${directoryCase?'': ' --form'}`;
  const { record: app } = await spawnRegistered(command, {
    cwd: root, env: {...process.env,SDABLE_NATIVE_ACCEPTANCE:undefined}, logPath: join(runDirectory, 'runtime.log'), resourceContext: context,
  }, () => {});
  onTestFinished(() => { stopResource(context); });
  const server=createServer(async(req,res)=>{
    let body='';for await(const chunk of req)body+=chunk.toString();
    if(req.url==='/session'){res.end(JSON.stringify({value:{sessionId:'fixture'}}));return;}
    if(body.includes('target.hide()'))process.kill(app.supervisorPid,'SIGUSR1');
    if(body.includes('target.show()'))process.kill(app.supervisorPid,'SIGUSR2');
    res.end(JSON.stringify({value:true}));
  });
  onTestFinished(() => server[Symbol.asyncDispose]());
  server.listen(0,'127.0.0.1');await once(server,'listening');
  const appPid = app.supervisorPid;
  const address = server.address();
  assert.ok(appPid && address && typeof address !== 'string');
  writeFileSync(join(runDirectory,'observation.json'),JSON.stringify({kind:'runtime.preview-tauri-observation',owner:{type:'runtime',instanceKey:runId},schemaVersion:1,revision:randomBytes(24).toString('hex'),data:{...app,pid:appPid,endpoint:`http://127.0.0.1:${address.port}`,nativeDriver:'cua-0.28.2',humanVisible:true,executablePath:executable,windowTitle:'Sdable Preview Directory Fixture'}}));
  writeFileSync(join(root,'request.json'),JSON.stringify({protocolVersion:1,bundleId:'tauri',action:'computer',runtimeRoot:root,runId,runDirectory,workspace:root,resourceContext:context,configuration:{kind:'tauri',execution:{kind:'hostProcess'},workingDirectory:'.',start:'fixture',environment:'',timeoutSeconds:60}}));
  writeFileSync(join(root,'scope.json'),JSON.stringify({pid:appPid,startedAt:app.supervisorStartedAt,supervisorPid:app.supervisorPid,supervisorStartedAt:app.supervisorStartedAt,executablePath:executable}));
  const child=spawn(agentBinary,[`agent_runtime::native_preview_live_tests::claude_acp_operates_native_preview_${directoryCase?'directory':'form'}`,'--exact','--ignored','--nocapture'],{stdio:'inherit',env:{...process.env,SDABLE_NATIVE_ACCEPTANCE:undefined,SDABLE_NATIVE_AGENT_ROOT:root,SDABLE_NATIVE_AGENT_BUNDLE:resolve(process.env.SDABLE_TEST_PREVIEW_TAURI_ROOT ?? '.runtime/preview-tauri')}});
  onTestFinished(async () => {
    if (child.exitCode === null && child.signalCode === null) {
      const exited = once(child, 'exit');
      child.kill();
      await exited;
    }
  });
  const [code]=await once(child,'exit');
  assert.equal(code,0,'Real Agent must submit the independent native receipt');
  assert.ok(existsSync(join(root,'agent-tools.json')));

});
