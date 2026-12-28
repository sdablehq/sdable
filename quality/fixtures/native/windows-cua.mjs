// Opt-in, interactive Windows x64. Run from the repository root with Node 24.
// Only the test executable can receive UIA input. Never use screen coordinates.
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { once } from 'node:events';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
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
const pipe = '\\\\.\\pipe\\sdable-cua-' + randomUUID().replaceAll('-', '');
const children = [];
function start(file, args = [], env = process.env) {
  const child = spawn(file, args, { windowsHide: true, env, stdio: ['pipe', 'pipe', 'inherit'] });
  const closed = once(child, 'close');
  children.push(async () => {
    child.stdin.end();
    const timer = setTimeout(() => child.kill(), 4000);
    try { assert.equal((await closed)[0], 0); } finally { clearTimeout(timer); }
  });
  return child;
}

async function fixture() {
  const child = start(exe);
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

try {
  await stageCuaDriver({ destination: root });
  execFileSync(join(process.env.SystemRoot, 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'),
    ['/nologo', '/out:' + exe, join(import.meta.dirname, 'WindowProbe.cs')]);
  const sibling = await fixture();
  const app = await fixture();
  const pid = app.pid;
  const policy = join(root, 'policy.json');
  const output = join(root, 'capture');
  mkdirSync(output);
  writeFileSync(policy, JSON.stringify({
    version: 3, expires_after: '2m', idle_timeout: '1m',
    allow: { tools: ['health_report', 'list_windows', 'get_window_state', 'set_value', 'end_session'] },
    resources: { apps: [{ executable: exe, windows: 'all', launch: false }],
      desktop: { applications: [pid], display: false }, files: { write: [{ dir: output, recursive: false }] } },
  }));
  const driver = start(join(root, 'cua-driver.exe'), ['serve', '--embedded', '--parent-liveness-stdio',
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
  async function verify(window_id) {
    const file = join(output, window_id + '.png');
    const worker = start(process.execPath, [join(import.meta.dirname, 'windows-cua-worker.mjs')]);
    const done = once(worker, 'exit', { signal: AbortSignal.timeout(20000) });
    worker.stdin.end(JSON.stringify({ pipe, driver: driver.pid, pid, window_id, file }));
    assert.equal((await done)[0], 0);
    assert.equal(await app.next(), 'matched');
    const png = readFileSync(file);
    assert.equal(png.subarray(0, 8).toString('hex'), '89504e470d0a1a0a');
    assert.ok(png.readUInt32BE(16) > 0 && png.readUInt32BE(20) > 0);
  }
  await verify(app.main);
  await verify(await app.modal());
  // Check the actual grant boundary using only our second synthetic process.
  await withCua(pipe, async call => {
    const other = await call.raw('get_window_state', { pid: sibling.pid, window_id: sibling.main, include_screenshot: false });
    console.log('Same executable, other PID observation:', other.isError ? 'rejected' : 'allowed (requires Host enforcement)');
  }, driver.pid);
  const exited = once(driver, 'exit', { signal: AbortSignal.timeout(5000) });
  driver.stdin.end();
  assert.equal((await exited)[0], 0);
  const socket = connect(pipe);
  try { await assert.rejects(once(socket, 'connect'), { code: 'ENOENT' }); }
  finally { socket.destroy(); }
  console.log('Verified main and modal UIA input, PNG capture, reconnect and pipe removal');
} finally {
  const failures = [];
  for (const close of children.reverse()) {
    try { await close(); } catch (error) { failures.push(error); }
  }
  rmSync(root, { recursive: true, force: true, maxRetries: 5 });
  if (failures.length) throw new AggregateError(failures, 'CUA probe shutdown failed');
}
