import assert from 'node:assert/strict';
import {spawn, spawnSync} from 'node:child_process';
import {mkdtempSync, readFileSync, writeFileSync, existsSync, realpathSync} from 'node:fs';
import {once} from 'node:events';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import { test, vi } from 'vitest';
import {withCua} from '../../../previews/tauri/src/cua-sdk.ts';
import {requireHealth} from '../../../previews/tauri/src/cua-computer.ts';
import {required} from '../../fixtures/assertions.ts';

interface OfficialTranscriptEntry {
  name: string;
  args: Record<string, unknown>;
  result?: unknown;
  error?: string;
}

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

test('official persistent Cua observation/action/verification pattern on a native form', {
  skip: !process.env.SDABLE_NATIVE_SEQUENCE_TEST || (!!process.env.SDABLE_NATIVE_CASE && process.env.SDABLE_NATIVE_CASE !== 'official'),
  timeout: 300_000,
}, async t => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'sdable-cua-official-')));
  const executable = join(root, 'fixture');
  const compiled = spawnSync('swiftc', ['quality/fixtures/native/native-directory-picker.swift', '-o', executable], {encoding:'utf8'});
  assert.equal(compiled.status,0,compiled.stderr);
  const receipt = join(root,'receipt.json');
  const app = spawn(executable,[receipt,'--form'],{stdio:'inherit',env:{...process.env,SDABLE_NATIVE_ACCEPTANCE:undefined}});
  t.onTestFinished(async () => {
      if (app.exitCode === null && app.signalCode === null) {
        const exited = once(app, 'exit');
        app.kill();
        await exited;
      }
    });
  const transcript: OfficialTranscriptEntry[] = [];
  console.log('Official Cua loop artifacts:', root);
  await withCua(process.env.SDABLE_NATIVE_CUA_SOCKET, async driver => {
    const call = async (name: string, args: Record<string, unknown>): Promise<unknown> => {
      try { const result = await driver(name,args); transcript.push({name,args,result}); return result; }
      catch(error) { transcript.push({name,args,error:String(error)}); throw error; }
      finally { writeFileSync(join(root,'transcript.json'),JSON.stringify(transcript,null,2)); }
    };
    requireHealth(await call('health_report',{}));
    let observedWindow: Record<string, unknown> | undefined;
    await vi.waitUntil(async () => {
      const listed = await call('list_windows',{pid:app.pid});
      const windows = Array.isArray(listed) ? records(listed, 'Cua returned an invalid window list')
        : records(record(listed, 'Cua returned an invalid window list').windows, 'Cua returned an invalid window list');
      observedWindow = windows.find(window => window.pid === app.pid && window.title === 'Sdable Preview Directory Fixture');
      return observedWindow;
    }, { timeout: 10_000, interval: 100 });
    const window = required(observedWindow, 'fixture main window must exist');
    assert.equal(typeof window.window_id, 'number', 'fixture window must have a numeric identity');
    const target = {pid:app.pid, window_id:window.window_id};
    const before = record(await call('get_window_state',{...target,screenshot_out_file:join(root,'before.png')}), 'Cua returned an invalid window state');
    const field = required(records(before.elements, 'Cua returned invalid accessibility elements')
      .find(element => element.role === 'AXTextField' && element.label === 'Validation text'), 'actual snapshot must identify the native field');
    assert.equal(typeof field.element_token, 'string', 'actual snapshot must identify the native field');
    const token = `SDable 中文 🧪 ${Date.now()}`;
    await call('type_text',{...target,element_token:field.element_token,text:token});
    const typed = record(await call('get_window_state',{...target,screenshot_out_file:join(root,'typed.png')}), 'Cua returned an invalid window state');
    const submit = required(records(typed.elements, 'Cua returned invalid accessibility elements')
      .find(element => element.role === 'AXButton' && element.label === 'Submit validation'), 'actual snapshot must identify Submit');
    assert.equal(typeof submit.element_token, 'string', 'actual snapshot must identify Submit');
    await call('click',{...target,element_token:submit.element_token});
    await vi.waitUntil(() => existsSync(receipt), { timeout: 3_000, interval: 50 });
    assert.deepEqual(JSON.parse(readFileSync(receipt,'utf8')),{submitted:token});
    await call('get_window_state',{...target,screenshot_out_file:join(root,'after.png')});
  });

});
