import assert from 'node:assert/strict';
import { vi } from 'vitest';
import {spawn, spawnSync} from 'node:child_process';
import {mkdtempSync, mkdirSync, writeFileSync, readFileSync, existsSync, realpathSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {createServer} from 'node:http';
import {once} from 'node:events';
import {randomBytes} from 'node:crypto';
import {withCua} from '../../../previews/tauri/src/cua-sdk.ts';
import { test as base } from '../../fixtures/native/resource-host.ts';
import { spawnRegistered, stopResource } from '@sdable/service-runtime/process-group';
import type {PreviewProviderAction} from '../../../previews/tauri/src/provider.ts';
import {required} from '../../fixtures/assertions.ts';

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function record(value: unknown, message: string): Record<string, unknown> {
  assert.ok(isRecord(value), message);
  return value;
}

function records(value: unknown, message: string): Record<string, unknown>[] {
  assert.ok(Array.isArray(value), message);
  for (const item of value) record(item, message);
  return value;
}

const test = base.extend<{ directoryPicker: string }>({
  directoryPicker: [async ({}, use) => {
    const root = realpathSync(mkdtempSync(join(tmpdir(), 'sdable-directory-picker-')));
    try {
      const fixture = join(root, 'fixture');
      const compiled = spawnSync('swiftc', ['quality/fixtures/native/native-directory-picker.swift', '-o', fixture], {encoding: 'utf8'});
      assert.equal(compiled.status, 0, compiled.stderr);
      await use(fixture);
    } finally {
      rmSync(root, {recursive: true, force: true});
    }
  }, {scope: 'file'}],
});

for (const inputMode of ['foreground', 'background']) test(`managed native ${inputMode} directory sequence confirms the exact selected path`, {skip: !process.env.SDABLE_NATIVE_SEQUENCE_TEST || process.env.SDABLE_NATIVE_PROVIDER_ONLY === '1' || (!!process.env.SDABLE_NATIVE_CASE && process.env.SDABLE_NATIVE_CASE !== inputMode) , timeout: 300_000}, async ({ preparedResource, onTestFinished, directoryPicker: fixture }) => {
  assert.ok(process.env.SDABLE_NATIVE_CUA_SOCKET, 'A real Sdable Host-owned Cua socket is required');
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'sdable-native-sequence-')));
  const selectedDirectory = join(root, '目录 🧪 with spaces'); mkdirSync(selectedDirectory);
  const receipt = join(root, 'receipt.json');
  const instanceKey = 'fixture::native';
  const providerPath = resolve(process.env.SDABLE_TEST_PREVIEW_TAURI_ROOT ?? '.runtime/preview-tauri', 'preview-tauri/provider.mjs');
  const { runDirectory, context } = preparedResource(root, root, 'fixture', 'native');
  const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;
  const { record: application } = await spawnRegistered(`exec ${quote(fixture)} ${quote(receipt)}`, {
    cwd: root, env: { ...process.env, SDABLE_NATIVE_ACCEPTANCE: undefined }, logPath: join(runDirectory, 'runtime.log'), resourceContext: context,
  }, () => {});
  onTestFinished(() => { stopResource(context); });
  const events: string[] = [];
  const server = createServer(async (req, res) => {
    let body = ''; for await (const chunk of req) body += chunk;
    if (req.url === '/session') { res.end(JSON.stringify({value: {sessionId: 'fixture'}})); return; }
    if (body.includes('target.hide()')) { events.push('hide'); process.kill(application.supervisorPid, 'SIGUSR1'); }
    if (body.includes('target.show()')) { events.push('show'); process.kill(application.supervisorPid, 'SIGUSR2'); }
    res.end(JSON.stringify({value: true}));
  });
  onTestFinished(() => server[Symbol.asyncDispose]());
  server.listen(0, '127.0.0.1'); await once(server, 'listening');
  const address = server.address();
  assert.ok(address !== null && typeof address !== 'string', 'fixture server must expose a TCP address');
  writeFileSync(join(runDirectory, 'observation.json'), JSON.stringify({kind:'runtime.preview-tauri-observation',owner:{type:'runtime',instanceKey},schemaVersion:1,revision:randomBytes(24).toString('hex'),data:{...application,pid: application.supervisorPid,
    endpoint: `http://127.0.0.1:${address.port}`, nativeDriver: 'cua-0.28.2', humanVisible: false,
    executablePath: fixture, windowTitle: 'Sdable Preview Directory Fixture'}}));
  let sequence = 0;
  console.log('Native fixture artifacts:', root);
  const call = async (operation: PreviewProviderAction, action: Record<string, unknown> = {}): Promise<Record<string, unknown>> => {
    const child = spawn(process.execPath, [providerPath, operation], {stdio:['pipe','pipe','pipe'], env: { ...process.env, SDABLE_NATIVE_ACCEPTANCE: undefined }});
    onTestFinished(async () => {
      if (child.exitCode === null && child.signalCode === null) {
        const exited = once(child, 'exit');
        child.kill();
        await exited;
      }
    });
    let stdout = '', stderr = ''; child.stdout.on('data', c => stdout += c); child.stderr.on('data', c => stderr += c);
    child.stdin.end(JSON.stringify({runtimeRoot:root, instanceKey, resourceContext:context, nativeDriverSocket:process.env.SDABLE_NATIVE_CUA_SOCKET, controlLease:'fixture-lease', inputMode, outputPath:join(root,`observation-${++sequence}.png`), ...action}));
    const [code] = await once(child, 'exit');
    writeFileSync(join(root, `observation-${sequence}.json`), JSON.stringify({operation, action, code, stdout, stderr}, null, 2));
    if (stderr) console.error(stderr);
    assert.equal(code, 0, stderr);
    const response: unknown = JSON.parse(stdout);
    return record(record(response, 'Preview provider returned an invalid response').result, 'Preview provider returned an invalid result');
  };
  const observedDialog = await vi.waitUntil(async () => {
    if (existsSync(receipt + '.ready.json')) {
      const ready = record(JSON.parse(readFileSync(receipt + '.ready.json', 'utf8')), 'Fixture returned an invalid readiness receipt');
      const observation = await call('computer', {action:'screenshot'});
      const targetObservation = record(observation.targetObservation, 'Preview returned an invalid target observation');
      return targetObservation.windowId === ready.windowId;
    }
    return false;
  }, { timeout: 15_000, interval: 100 });
  assert.ok(observedDialog, 'Observe the actual ready sheet before sending input');
  const scope = await call('nativeScope');
  const provider = await import(providerPath);
  await withCua(process.env.SDABLE_NATIVE_CUA_SOCKET, async driverCall => {
    let windowId: number | undefined;
    const observe = async (): Promise<Record<string, unknown>> => {
      const observation = await call('computer',{action:'screenshot'});
      const targetObservation = record(observation.targetObservation, 'Preview returned an invalid target observation');
      const observedWindowId = targetObservation.windowId;
      if (typeof observedWindowId !== 'number') throw new Error('Preview observation must identify the native window');
      windowId=observedWindowId;
      return observation;
    };
    const native = async(name: string, args: Record<string, unknown> = {}): Promise<Record<string, unknown>> => {
      const result=await provider.execute('nativeTool',{runtimeRoot:root,instanceKey,resourceContext:context,
        controlLease:'fixture-lease',nativeScope:scope,name,
        arguments:{pid:application.supervisorPid,window_id:required(windowId),delivery_mode:inputMode,...args}},driverCall);
      const resultRecord = record(result, 'Native tool returned an invalid result');
      writeFileSync(join(root,`native-${++sequence}.json`),JSON.stringify(result,null,2));
      assert.ok(!resultRecord.isError,JSON.stringify(result));
      return resultRecord;
    };
    await observe();
    await native('hotkey',{keys:['cmd','shift','g']});
    await new Promise(resolve=>setTimeout(resolve,500));
    await observe();
    await native('type_text',{text:selectedDirectory});
    await observe();
    await native('press_key',{key:'return'});
    await new Promise(resolve=>setTimeout(resolve,500));
    await observe();
    await native('press_key',{key:'return'});
    await vi.waitUntil(() => existsSync(receipt), { timeout: 3_000, interval: 50 });
    assert.deepEqual(JSON.parse(readFileSync(receipt,'utf8')),{selected:selectedDirectory,confirmed:true});
    await observe();
    await native('hotkey',{keys:['ctrl','cmd','k']});
    await native('click',{x:100,y:300});
    const inputs=records(JSON.parse(readFileSync(receipt+'.input.json','utf8')), 'Fixture returned invalid input events');
    assert.equal(inputs.filter(event=>event.type===11).at(-1)?.flags,0);
    assert.deepEqual(inputs.filter(event=>event.type===1||event.type===3).at(-1),{type:1,flags:0});
  });
  await call('releaseComputer');
  await assert.rejects(call('computer',{action:'keypress',keys:['ENTER']}),/Retired native action/);


});

test('managed Tauri instances preserve presentation, capture and independent stop', {skip: !process.env.SDABLE_NATIVE_SEQUENCE_TEST || !!process.env.SDABLE_NATIVE_CASE , timeout: 300_000}, async ({ onTestFinished }) => {
const child = spawn(process.execPath, [resolve('quality/checks/verify-tauri-preview-provider.ts')], {stdio: 'inherit', env: { ...process.env, SDABLE_NATIVE_ACCEPTANCE: undefined }});
onTestFinished(async () => {
    if (child.exitCode === null && child.signalCode === null) {
      const exited = once(child, 'exit');
      child.kill();
      await exited;
    }
  });
const [code] = await once(child, 'exit');
assert.equal(code, 0, 'Real Tauri Provider acceptance must pass');
});
