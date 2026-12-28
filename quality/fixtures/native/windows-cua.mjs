// Opt-in, interactive Windows x64. Run from the repository root with Node 24.
// Only the test executable can receive UIA input. Never use screen coordinates.
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { connect } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as sleep } from 'node:timers/promises';
import { stageCuaDriver } from '../../../tooling/build/src/stage-cua-driver.ts';
import { withCua } from '../../../previews/tauri/src/cua-sdk.ts';

assert.equal(process.platform + '-' + process.arch, 'win32-x64');
const root = mkdtempSync(join(tmpdir(), 'sdable-cua-'));
const exe = join(root, 'WindowProbe.exe');
const host = process.argv.includes('--host-check')
  ? createInterface({ input: process.stdin })[Symbol.asyncIterator]() : null;
const children = [];
async function start(file, args = [], env = process.env) {
  const child = spawn(file, args, { windowsHide: true, env, stdio: ['pipe', 'pipe', 'inherit'] });
  const closed = new Promise(resolve => child.once('close', resolve));
  let failure;
  child.on('error', error => { failure = error; });
  child.stdin.on('error', error => { failure = error; });
  children.push(async () => {
    child.stdin.end();
    const timer = setTimeout(() => child.kill(), 4000);
    try {
      const code = await closed;
      if (failure) throw failure;
      assert.equal(code, 0);
    } finally { clearTimeout(timer); }
  });
  await once(child, 'spawn');
  return child;
}

async function fixture(initial) {
  const child = await start(exe, [initial]);
  const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  async function next() {
    let timer;
    try {
      const line = await Promise.race([lines.next(), new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error('Fixture did not acknowledge event')), 7000);
      })]);
      assert.equal(line.done, false);
      return line.value;
    } finally { clearTimeout(timer); }
  }
  async function windowId(kind) {
    const [label, number] = (await next()).split(' ');
    assert.equal(label, kind);
    assert.ok(Number.isSafeInteger(+number) && +number > 0);
    return +number;
  }
  return { pid: child.pid, main: await windowId('main'), next, async modal() {
    child.stdin.write('modal\n');
    return windowId('modal');
  }};
}

const failures = [];
try {
  await stageCuaDriver({ destination: root });
  execFileSync(join(process.env.SystemRoot, 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'),
    ['/nologo', '/out:' + exe, join(import.meta.dirname, 'WindowProbe.cs')]);
  const sentinel = randomUUID();
  const sibling = await fixture(sentinel);
  const app = await fixture('fixture');
  const pid = app.pid;

  const output = join(root, 'capture');
  mkdirSync(output);
  async function authorize(window_id) {
    const pipe = '\\\\.\\pipe\\sdable-cua-' + randomUUID().replaceAll('-', '');
    const policy = join(root, window_id + '.json');
    let manifest;
    if (host) {
      console.log(JSON.stringify({ pid, window_id, output, exe }));
      manifest = JSON.parse((await host.next()).value);
    } else {
      manifest = {
        version: 3, expires_after: '2m', idle_timeout: '1m',
        allow: { tools: ['health_report', 'get_window_state', 'set_value', 'end_session'] },
        resources: { desktop: { windows: [{pid, window_id}], display: false },
          files: { write: [{ dir: output, recursive: false }] } },
      };
    }
    assert.deepEqual(manifest.resources.desktop, { windows: [{pid, window_id}], display: false });
    assert.equal(manifest.resources.apps, undefined);
    writeFileSync(policy, JSON.stringify(manifest));
    const driver = await start(join(root, 'cua-driver.exe'), ['serve', '--embedded', '--parent-liveness-stdio',
      '--host-bundle-id', 'com.sdable.desktop', '--socket', pipe, '--permission-mode', 'bounded',
      '--capability-manifest', policy, '--approve-capability-manifest'], {
      SystemRoot: process.env.SystemRoot, TEMP: process.env.TEMP, USERPROFILE: process.env.USERPROFILE,
      CUA_DRIVER_EMBEDDED: '1', CUA_DRIVER_HOST_BUNDLE_ID: 'com.sdable.desktop',
      CUA_DRIVER_RS_TELEMETRY_ENABLED: 'false', CUA_DRIVER_EMBEDDED_HOST_PID: String(process.pid),
    });
    driver.stdout.resume();
    for (let i = 0; ; i++) {
      try { await withCua(pipe, async () => {}, driver.pid); break; }
      catch (error) {
        if (i >= 40 || driver.exitCode !== null || error.code === 'CUA_ENDPOINT_MISMATCH') throw error;
        await sleep(100);
      }
    }
    return { driver, pipe };
  }
  async function verify(window_id) {
    const { driver, pipe } = await authorize(window_id);
    const file = join(output, window_id + '.png');
    const worker = await start(process.execPath, [join(import.meta.dirname, 'windows-cua-worker.mjs')]);
    const done = once(worker, 'exit', { signal: AbortSignal.timeout(20000) });
    worker.stdin.end(JSON.stringify({ pipe, driver: driver.pid, pid, window_id, file }));
    assert.equal((await done)[0], 0);
    assert.equal(await app.next(), 'matched');
    const png = readFileSync(file);
    assert.equal(png.subarray(0, 8).toString('hex'), '89504e470d0a1a0a');
    execFileSync(exe, [window_id === app.main ? 'main' : 'modal', file], { timeout: 5000 });
    await withCua(pipe, async call => {
      // Another SDK client can still read the granted window. This rules
      // out treating bounded mode as authentication of a specific Worker.
      const current = await call('get_window_state', { pid, window_id, include_screenshot: false });
      assert.equal(current.window_id, window_id);
      assert.ok(current.elements.some(e => e.role === 'Edit' && e.value === 'sdable-probe'));
      const denied = [{pid:sibling.pid, window_id:sibling.main}];
      if (window_id !== app.main) denied.push({pid, window_id:app.main});
      for (const target of denied) {
        const forbidden = join(output, 'denied-' + target.window_id + '.png');
        await assert.rejects(call('get_window_state', { ...target, include_screenshot:true, screenshot_out_file:forbidden }),
          error => error.code === 'CUA_TOOL_ERROR' && error.data.errorCode === 'bounded_resource_outside_manifest');
        assert.equal(existsSync(forbidden), false);
      }
    }, driver.pid);
    let closed = false;
    let staleRejected = false;
    await assert.rejects(withCua(pipe, async call => {
      const before = await call('get_window_state', { pid, window_id, include_screenshot:false });
      assert.equal(before.pid, pid);
      assert.equal(before.window_id, window_id);
      const exited = once(driver, 'exit', { signal: AbortSignal.timeout(5000) });
      driver.stdin.end();
      assert.equal((await exited)[0], 0);
      closed = true;
      try { await call('get_window_state', { pid, window_id, include_screenshot:false }); }
      catch (error) { staleRejected = true; throw error; }
    }, driver.pid));
    assert.ok(closed && staleRejected, 'an existing SDK client must lose its grant on shutdown');
    const socket = connect(pipe);
    try { await assert.rejects(once(socket, 'connect'), { code: 'ENOENT' }); }
    finally { socket.destroy(); }
    return pipe;
  }
  if (host && process.argv.includes('--private')) {
    const { stagePreviewTauriRuntime } = await import('../../../previews/tauri/scripts/composition.ts');
    await stagePreviewTauriRuntime(root);
    for (const kind of ['main', 'modal']) {
      const window_id = kind === 'main' ? app.main : await app.modal();
      console.log(JSON.stringify({ kind, root, output, pid, window_id, exe, siblingPid: sibling.pid, sibling: sibling.main }));
      const { file } = JSON.parse((await host.next()).value);
      assert.equal(await app.next(), 'matched');
      execFileSync(exe, [kind, file], { timeout: 5000 });
    }
  } else {
    const prior = await verify(app.main);
    const next = await verify(await app.modal());
    assert.notEqual(next, prior);
    console.error('Verified exact HWND/PID, modal reauthorization, sibling and parent refusal, PNG and pipe removal. A second client could read the grant.');
  }
} catch (error) {
  failures.push(error);
} finally {
  if (host) process.stdin.destroy();
  for (const close of children.reverse()) {
    try { await close(); } catch (error) { failures.push(error); }
  }
  try { rmSync(root, { recursive: true, force: true, maxRetries: 5 }); }
  catch (error) { failures.push(error); }
  if (failures.length) throw new AggregateError(failures, 'CUA probe failed');
}
