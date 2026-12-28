import assert from 'node:assert/strict';
import { test, vi } from 'vitest';
import { CuaDriver, type CuaDriverLike, type ToolResult } from '@trycua/cua-driver';
import { errorDiagnostics } from '@sdable/node-operations/error-diagnostics';
import { withCua, type CuaCall } from './cua-sdk.ts';

const endpoint = process.platform === 'win32'
  ? String.raw`\\.\pipe\sdable-cua-0123456789abcdef0123456789abcdef`
  : '/tmp/sdable-cua-sdk-adapter-test.sock';
const metadata = {
  driverVersion: '0.28.2', contractVersion: '0.8.0', toolsListSchemaVersion: '1',
  capabilityVersion: '3', mcpProtocolVersion: '2025-06-18', pid: 42,
  embedded: true, hostBundleId: 'com.sdable.desktop',
};
const result: ToolResult = {
  text: '', images: [], structuredJson: '{"accepted":true}', isError: false, degraded: false,
  rawJson: '{"content":[],"structuredContent":{"accepted":true}}',
};

function fakeDriver(overrides: Record<string, unknown> = {}): CuaDriverLike {
  return {
    metadata: async () => metadata,
    callTool: async () => result,
    endSession: async () => ({ session: 'implicit', active: false }),
    uniffiDestroy: () => {},
    ...overrides,
  } as unknown as CuaDriverLike;
}

test('the SDK connection rejects a saved call after its operation ends', async t => {
  let sdkCalls = 0;
  const driver = fakeDriver({ callTool: async () => { sdkCalls += 1; return result; } });
  const connect = vi.spyOn(CuaDriver, 'connect').mockImplementation(() => driver);
  t.onTestFinished(() => connect.mockRestore());
  let saved: CuaCall | undefined;
  const value = await withCua(endpoint, async call => { saved = call; return call('health_report', {}); });
  assert.deepEqual(value, { accepted: true });
  assert.ok(saved);
  await assert.rejects(saved('health_report', {}), { code: 'CUA_SESSION_ENDED' });
  assert.equal(sdkCalls, 1);
});

test('connection cleanup cancels an in-flight SDK call before ending its session', async t => {
  const events: string[] = [];
  const driver = fakeDriver({
    callTool: (_name: string, _args: string, options: { signal: AbortSignal }) => new Promise<ToolResult>((_, reject) => {
      options.signal.addEventListener('abort', () => { events.push('abort'); reject(new Error('cancelled')); }, { once: true });
    }),
    endSession: async () => { events.push('endSession'); return { session: 'implicit', active: false }; },
    uniffiDestroy: () => { events.push('destroy'); },
  });
  const connect = vi.spyOn(CuaDriver, 'connect').mockImplementation(() => driver);
  t.onTestFinished(() => connect.mockRestore());
  await withCua(endpoint, call => { void call('click', {}).catch(() => {}); });
  assert.deepEqual(events, ['abort', 'endSession', 'destroy']);
});

test('a cleanup failure remains secondary to the operation error', async t => {
  const cleanup = new Error('session cleanup failed');
  const driver = fakeDriver({ endSession: async () => { throw cleanup; } });
  const connect = vi.spyOn(CuaDriver, 'connect').mockImplementation(() => driver);
  t.onTestFinished(() => connect.mockRestore());
  const primary = new Error('operation failed');
  await assert.rejects(withCua(endpoint, async call => {
    await call('health_report', {});
    throw primary;
  }), error => {
    assert.equal(error, primary);
    assert.deepEqual(errorDiagnostics(error).handlingErrors,[errorDiagnostics(cleanup)]);
    return true;
  });
});

test('the first SDK response must match the driver PID supplied by the Host', async t => {
  const connect = vi.spyOn(CuaDriver, 'connect').mockImplementation(() => fakeDriver());
  t.onTestFinished(() => connect.mockRestore());
  let calls = 0;
  await assert.rejects(withCua(endpoint, () => ++calls, 43), { code: 'CUA_ENDPOINT_MISMATCH' });
  assert.equal(calls, 0);
  assert.equal(await withCua(endpoint, () => ++calls, metadata.pid), 1);
});

test('an incompatible Host endpoint never enters the operation', async t => {
  let operated = false;
  let ended = false;
  let destroyed = false;
  const driver = fakeDriver({
    metadata: async () => ({ ...metadata, hostBundleId: 'another.host' }),
    endSession: async () => { ended = true; return { session: 'implicit', active: false }; },
    uniffiDestroy: () => { destroyed = true; },
  });
  const connect = vi.spyOn(CuaDriver, 'connect').mockImplementation(() => driver);
  t.onTestFinished(() => connect.mockRestore());
  await assert.rejects(withCua(endpoint, () => { operated = true; }), { code: 'CUA_ENDPOINT_MISMATCH' });
  assert.equal(operated, false);
  assert.equal(ended, false);
  assert.equal(destroyed, true);
});

test('native raw upstream failures retain every legal protocol field', async t => {
  const original = {isError:true,structuredContent:{errorId:'upstream-id'},_meta:{trace:'original'},content:[
    {type:'text',text:'failure',annotations:{audience:['assistant']}},
    {type:'image',mimeType:'image/png',data:'AQID'},
  ]};
  const driver = fakeDriver({callTool:async()=>({...result,isError:true,rawJson:JSON.stringify(original)})});
  const connect = vi.spyOn(CuaDriver,'connect').mockImplementation(()=>driver);
  t.onTestFinished(()=>connect.mockRestore());
  assert.deepEqual(await withCua(endpoint,call=>call.raw('click',{})),original);
});

test.each([
  {content:[{type:'image',data:'AQID'}]},
  {content:[{type:'image',data:'AQID',mimeType:42}]},
  {content:[],_meta:'invalid metadata'},
  {content:[],isError:'false'},
])('native malformed raw results fail at the dependency owner before Host success: %j',async raw=>{
  const driver = fakeDriver({callTool:async()=>({...result,rawJson:JSON.stringify(raw)})});
  const connect = vi.spyOn(CuaDriver,'connect').mockImplementation(()=>driver);
  try {
    await assert.rejects(withCua(endpoint,call=>call.raw('click',{})),error=>{
      assert.ok(error instanceof Error && 'code' in error && error.code==='CUA_INVALID_RESULT');
      assert.ok('data' in error);
      assert.deepEqual(error.data,{tool:'click',result:raw});
      assert.ok(error.cause,'Standard schema validation is retained as the original cause');
      return true;
    });
  } finally {connect.mockRestore();}
});
