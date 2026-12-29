import { stageBundleWriterLock } from "@sdable/build-tools/stage-bundle-writer-lock";
import { stageCuaFixture } from "../../fixtures/native/stage-cua-fixture.ts";
import assert from 'node:assert/strict';
import { test as base, type TestContext, vi } from 'vitest';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { createInterface } from 'node:readline';
import { setTimeout as delay } from 'node:timers/promises';
import { stagePreviewTauriRuntime } from '../../../previews/tauri/scripts/stage-preview-tauri.ts';
import { stageCuaDriver } from '../../../tooling/build/src/stage-cua-driver.ts';
import { withCua, type CuaCall } from '../../../previews/tauri/src/cua-sdk.ts';

const repository = fileURLToPath(new URL('../../..', import.meta.url));
const rejected = { content: [{ text: 'Missing required integer field: pid', type: 'text' }], isError: true };

type CleanupContext = Pick<TestContext, 'onTestFinished'>;
const test = base
  .extend('runtimeTemplate', { scope: 'file' }, async ({}, { onCleanup }) => {
    const root = mkdtempSync(join(tmpdir(), 'sdable-cua-runtime-template-'));
    onCleanup(() => rmSync(root, { recursive: true, force: true }));
    await stagePreviewTauriRuntime(root, { sourceRoot: repository });
    stageBundleWriterLock(repository, join(root, "service-bundle"));
    return root;
  })
  .extend('fakeSdk', { scope: 'file' }, async ({}, { onCleanup }) => {
    const root = mkdtempSync(join(tmpdir(), 'sdable-cua-sdk-template-'));
    onCleanup(() => rmSync(root, { recursive: true, force: true }));
    await stageCuaFixture(root);
    return join(root, 'node_modules/@trycua/cua-driver/dist/index.js');
  })
  .extend('driverTemplate', { scope: 'file' }, async ({}, { onCleanup }) => {
    const root = mkdtempSync(join(tmpdir(), 'sdable-cua-driver-template-'));
    onCleanup(() => rmSync(root, { recursive: true, force: true }));
    await stageCuaDriver({ root: repository, destination: root });
    return root;
  });


async function within<T>(promise: Promise<T>, ms = 6000): Promise<T> {
  const result = await vi.waitUntil(() => promise.then(value => ({ value })), { timeout: ms });
  return result.value;
}

async function staged(t: CleanupContext, runtimeTemplate: string, fakeSdk?: string) {
  const root = mkdtempSync(join(tmpdir(), 'sdable-cua-sdk-channel-'));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  cpSync(runtimeTemplate, root, { recursive: true });
  mkdirSync(join(root, 'attempts', 'fixture-run'), { recursive: true });
  const native = join(root, 'preview-tauri');
  if (fakeSdk) cpSync(fakeSdk, join(native, 'node_modules/@trycua/cua-driver/dist/index.js'));
  writeFileSync(join(native, 'provider.mjs'), [
    'export async function execute(action, request, call) {',
    '  if (call) return call.raw(request.name, request.arguments);',
    '  return { action, request };',
    '}',
  ].join('\n'));
  const { execute } = await import(pathToFileURL(join(root, 'service-bundle/entry.mjs')).href);
  const configuration = await execute({ protocolVersion: 1, bundleId: 'tauri', action: 'template', kind: 'tauri' });
  return { root, native, execute, configuration };
}

async function daemon(t: CleanupContext, directory: string, driverTemplate: string) {
  mkdirSync(directory, { recursive: true });
  cpSync(driverTemplate, directory, { recursive: true });
  const socket = join(directory, 'host.sock');
  const child = spawn(join(directory, 'cua-driver'), ['serve', '--embedded', '--socket', socket,
    '--host-bundle-id', 'com.sdable.desktop', '--no-overlay'], { stdio: ['ignore', 'ignore', 'pipe'] });
  let stderr = '';
  child.stderr?.on('data', bytes => { stderr += bytes; });
  const stop = async () => {
    if (child.exitCode !== null || child.signalCode !== null) return;
    const closed = once(child, 'close');
    child.kill('SIGTERM');
    try { await within(closed, 3000); }
    catch { child.kill('SIGKILL'); await within(closed, 3000); }
  };
  t.onTestFinished(stop);
  await vi.waitUntil(() => {
    if (existsSync(socket)) return true;
    if (child.exitCode !== null) throw new Error(`Cua daemon exited: ${stderr}`);
    return false;
  }, { timeout: 5_000, interval: 50 });
  assert.ok(existsSync(socket), `Cua daemon socket was not created: ${stderr}`);
  return { socket, child, stop };
}

function request(f: Awaited<ReturnType<typeof staged>>) {
  return {
    protocolVersion: 1, bundleId: 'tauri', action: 'nativeTool',
    configuration: f.configuration, runtimeRoot: f.root, workspace: f.root, runId: 'fixture-run',
    runDirectory: join(f.root, 'attempts', 'fixture-run'),
    arguments: { name: 'get_window_state', arguments: { pid: 'wrong' }, controlLease: 'fixture-lease' },
  };
}

function worker(t: CleanupContext, f: Awaited<ReturnType<typeof staged>>, socket: string) {
  const child = spawn(process.execPath, [join(f.native, 'worker.mjs'), socket], { stdio: ['pipe', 'pipe', 'pipe'] });
  let stderr = '';
  child.stderr.on('data', bytes => { stderr += bytes; });
  const lines = createInterface({ input: child.stdout });
  const messages = lines[Symbol.asyncIterator]();
  const closed = once(child, 'close');
  t.onTestFinished(async () => {
    if (child.exitCode === null && child.signalCode === null) {
      child.kill('SIGKILL');
      await within(closed, 3000);
    }
    lines.close();
  });
  return {
    child, closed,
    send(value: unknown) { child.stdin.write(JSON.stringify(value) + '\n'); },
    async read() {
      const next = await within(messages.next());
      assert.equal(next.done, false, stderr || 'Cua worker closed without response');
      return JSON.parse(next.value) as Record<string, unknown>;
    },
  };
}

test('Service entry routes valid native operations and rejects foreign configuration', { timeout: 60_000 }, async ({ runtimeTemplate, onTestFinished }) => {
  const t = { onTestFinished };
  const f = await staged(t, runtimeTemplate);
  const web = await f.execute({ protocolVersion: 1, bundleId: 'web', action: 'template', kind: 'web' });
  for (const action of ['computer', 'capture', 'nativeScope', 'nativeTool', 'releaseComputer', 'present']) {
    const input = { ...request(f), action };
    const result = await f.execute(input);
    assert.equal(result.action, action);
    assert.equal(result.request.instanceKey, input.runId);
    assert.deepEqual(result.request.arguments, input.arguments.arguments);
    await assert.rejects(f.execute({ ...input, bundleId: 'web', configuration: web }), /Unsupported Service Bundle action/);
    await assert.rejects(f.execute({ ...input, configuration: web }), /Configuration does not belong to this Bundle/);
  }
  await assert.rejects(f.execute({ ...request(f), protocolVersion: 0 }), /Unsupported Service Bundle protocol/);
});

test('real SDK preserves rejection envelope, closes implicit session, and leaves Host daemon running', { timeout: 60_000 }, async ({ driverTemplate, onTestFinished }) => {
  const t = { onTestFinished };
  const root = mkdtempSync(join(tmpdir(), 'sdable-cua-real-'));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const host = await daemon(t, root, driverTemplate);
  let retained: CuaCall | undefined;
  const result = await withCua(host.socket, async call => {
    retained = call;
    assert.deepEqual(await call.raw('get_window_state', { pid: 'wrong' }), rejected);
    return call.raw('get_window_state', { pid: 'wrong' });
  });
  assert.deepEqual(result, rejected);
  assert.ok(retained);
  await assert.rejects(retained.raw('health_report', {}), error =>
    error instanceof Error && 'code' in error && error.code === 'CUA_SESSION_ENDED');
  assert.equal(host.child.exitCode, null, 'the SDK client must not stop the Host daemon');
});

test('real SDK worker remains idle, fails once after daemon loss, then a fresh daemon recovers', { timeout: 60_000 }, async ({ runtimeTemplate, driverTemplate, onTestFinished }) => {
  const t = { onTestFinished };
  const f = await staged(t, runtimeTemplate);
  const first = await daemon(t, join(f.root, 'daemon-one'), driverTemplate);
  const current = worker(t, f, first.socket);
  current.send(request(f));
  assert.deepEqual((await current.read()).result, rejected);
  await delay(1200);
  assert.equal(current.child.exitCode, null);
  current.send(request(f));
  assert.deepEqual((await current.read()).result, rejected);
  await first.stop();
  const fatal = await current.read();
  assert.equal(fatal.fatal, true);
  assert.match(String(fatal.error), /Cua|cua|Transport|connect/);
  assert.deepEqual(await within(current.closed), [1, null]);
  const replacement = await daemon(t, join(f.root, 'daemon-two'), driverTemplate);
  const fresh = worker(t, f, replacement.socket);
  fresh.send(request(f));
  assert.deepEqual((await fresh.read()).result, rejected);
  fresh.child.stdin.end();
  assert.deepEqual(await within(fresh.closed), [0, null]);
  assert.equal(replacement.child.exitCode, null);
});

test('Cua boundary preserves image metadata and never replays an aborted call', { timeout: 60_000 }, async ({ runtimeTemplate, fakeSdk, onTestFinished }) => {
  const t = { onTestFinished };
  const f = await staged(t, runtimeTemplate, fakeSdk);
  const sdk = await import(pathToFileURL(join(f.native, 'cua-sdk.mjs')).href);
  const raw = {
    content: [
      { type: 'text', text: 'bounded resource rejected' },
      { type: 'image', data: 'abc', mimeType: 'image/png', annotations: { priority: 1 } },
    ], structuredContent: { effect: 'unverifiable', error: 'bounded_resource_outside_manifest' },
    isError: true, _meta: { opaque: { nested: true } },
  };
  let retained: CuaCall | undefined;
  assert.deepEqual(await sdk.withCua(f.root, async (call: CuaCall) => {
    retained = call;
    return call.raw('fixture_raw', { pid: 42 });
  }), raw);
  await assert.rejects(retained!.raw('fixture_raw', {}), /connection ended/);
  const originalTimeout = AbortSignal.timeout;
  const timeout = vi.spyOn(AbortSignal, 'timeout').mockImplementation((ms: number) => originalTimeout(ms === 45_000 ? 20 : ms));
  t.onTestFinished(() => timeout.mockRestore());
  await assert.rejects(sdk.withCua(f.root, async (call: CuaCall) =>
    call.raw('fixture_hang', { pid: 42, text: 'once' })), /timed out; input was not replayed/);
  const events = readFileSync(join(f.root, 'sdk-events.jsonl'), 'utf8').trim().split('\n').map(line => JSON.parse(line));
  assert.equal(events.filter(event => event.name === 'fixture_hang').length, 1);
  assert.equal(events.filter(event => event.name === 'fixture_raw').length, 1);
  assert.equal(events.filter(event => event.event === 'endSession').length, 2);
});

test('SDK transport error fails once and a fresh connection can observe again', { timeout: 60_000 }, async ({ runtimeTemplate, fakeSdk, onTestFinished }) => {
  const t = { onTestFinished };
  const f = await staged(t, runtimeTemplate, fakeSdk);
  const sdk = await import(pathToFileURL(join(f.native, 'cua-sdk.mjs')).href);
  let failedCall: CuaCall | undefined;
  await assert.rejects(sdk.withCua(f.root, async (call: CuaCall) => {
    failedCall = call;
    return call.raw('fixture_throw', { pid: 42, text: 'once' });
  }), /fixture transport lost/);
  assert.ok(failedCall);
  await assert.rejects(failedCall.raw('fixture_raw', {}), /connection ended/);
  const fresh = await sdk.withCua(f.root, (call: CuaCall) => call.raw('fixture_raw', { pid: 42 }));
  assert.equal(fresh.isError, true);
  const events = readFileSync(join(f.root, 'sdk-events.jsonl'), 'utf8').trim().split('\n').map(line => JSON.parse(line));
  assert.deepEqual(events.filter(event => event.name).map(event => event.name), ['fixture_throw', 'fixture_raw']);
});

test('missing SDK endpoint never enters a native operation', { timeout: 60_000 }, async () => {
  let entered = false;
  await assert.rejects(within(withCua('/tmp/sdable-missing-cua-socket', async () => {
    entered = true;
  })), /DriverError|Transport|connect/);
  assert.equal(entered, false);
});
