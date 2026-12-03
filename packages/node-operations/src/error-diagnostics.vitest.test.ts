import assert from 'node:assert/strict';
import { test } from 'vitest';
import { appendHandlingError, errorDiagnostics } from './error-diagnostics.ts';

test('throwing getters are captured once after identity and later handling stays visible', () => {
  const primary = new Error('collected first');
  let calls = 0;
  Object.defineProperty(primary, 'cause', { get() { calls++; throw new Error('getter failed'); } });
  const first = errorDiagnostics(primary);
  assert.ok(first.errorId);
  assert.equal(first.message, 'collected first');
  assert.ok(first.diagnosticLosses?.some(loss => loss.reason === 'getterFailed' && loss.path.endsWith('.cause')));
  const second = errorDiagnostics(appendHandlingError(primary, new Error('cleanup failed')));
  assert.equal(second.errorId, first.errorId);
  assert.equal(second.handlingErrors?.[0]?.message, 'cleanup failed');
  assert.equal(calls, 1);
});

test('opaque JSON values and unknown extensions roundtrip without historical identity', () => {
  for (const data of [null, 7, [true, { vendor: 'extension' }], { future: { enabled: true } }]) {
    const result = errorDiagnostics({ code: 40001, message: 'historical failure', data });
    assert.equal(result.errorId, undefined);
    assert.deepEqual(JSON.parse(JSON.stringify(result)).data, data);
  }
});

test('native identity shares through wrappers, independent occurrences differ, loss and disclosure are explicit', () => {
  const cause = new Error('OS refused token=letters');
  const error = Object.assign(new Error('outer', { cause }), { data: { password: 'secret', phase:'close', long:'x'.repeat(10_000), list:Array.from({length:60}, (_,i)=>i) } });
  const result = errorDiagnostics(error);
  assert.equal(result.errorId, result.causes?.[0]?.errorId);
  assert.equal(result.errorId, errorDiagnostics(error).errorId);
  assert.notEqual(result.errorId, errorDiagnostics(new Error('outer')).errorId);
  const text = JSON.stringify(result);
  assert.ok(!text.includes('letters') && !text.includes('secret'));
  assert.ok(result.diagnosticLosses?.some(loss => loss.reason === 'textLimit'));
  assert.ok(result.diagnosticLosses?.some(loss => loss.reason === 'itemLimit' && loss.omittedCount === 10));
  assert.ok(text.includes('close'));
  error.cause = error;
  assert.ok(errorDiagnostics(error).diagnosticLosses?.some(loss => loss.reason === 'cycle'));
});


test('array getters never escape, are observed once and cannot consume the causal budget', () => {
  let reads = 0;
  const array = new Array(1);
  Object.defineProperty(array, 0, { get() { reads++; throw new Error('array getter'); } });
  const primary = Object.assign(new Error('primary IO error', { cause: Object.assign(new Error('OS denied'), { code:'EACCES' }) }), { data:array, handlingErrors:array });
  const first = errorDiagnostics(primary);
  assert.equal(first.causes?.[0]?.code, 'EACCES');
  assert.ok(first.diagnosticLosses?.some(loss => loss.reason === 'getterFailed'));
  assert.doesNotThrow(() => errorDiagnostics(primary));
  assert.equal(reads, 1);
  const bulky = Object.assign(new Error('primary', { cause:Object.assign(new Error('deep native cause'),{code:'EIO'}) }),
    {data:Array.from({length:50},()=>Array.from({length:50},()=> 'extra'))});
  assert.equal(errorDiagnostics(bulky).causes?.[0]?.code, 'EIO');
  const occurrence = errorDiagnostics(bulky).errorId;
  bulky.cause = new Error('a later observation');
  assert.equal(errorDiagnostics(bulky).errorId, occurrence);
});


test('proxy enumeration is captured once and quoted or escaped JSON credentials are redacted', () => {
  let calls = 0;
  const data = new Proxy({}, { ownKeys() { calls++; throw new Error('enumeration failed'); } });
  const primary = Object.assign(new Error('primary'), { data });
  assert.doesNotThrow(() => errorDiagnostics(primary));
  assert.doesNotThrow(() => errorDiagnostics(primary));
  assert.equal(calls, 1);
  for (const raw of ['{"token":"plainsecret","password":"abc"}', JSON.stringify('{"token":"escapedsecret"}')]) {
    const projected = errorDiagnostics(Object.assign(new Error('worker failed'), { data:{raw} }));
    const output = JSON.stringify(projected);
    for (const secret of ['plainsecret','"abc"','escapedsecret']) assert.ok(!output.includes(secret));
    assert.ok(output.includes('redacted'));
  }
});


test('proxy array length is captured once while plain owned context accepts new observations', () => {
  let reads = 0;
  const data = new Proxy([], { get(target,key,receiver) { if (key === 'length') { reads++; throw new Error('length getter'); } return Reflect.get(target,key,receiver); } });
  const primary = Object.assign(new Error('primary'),{data,handlingErrors:data});
  const first = errorDiagnostics(primary);
  assert.ok(first.diagnosticLosses?.some(loss => loss.path.endsWith('.length')));
  assert.doesNotThrow(()=>errorDiagnostics(primary));
  assert.equal(reads,1);
  const context: Record<string,unknown> = {operation:'close'};
  const owned = Object.assign(new Error('owned'),{data:{context}});
  const id = errorDiagnostics(owned).errorId;
  context.phase = 'output';
  const current = errorDiagnostics(owned);
  assert.equal(current.errorId,id);
  assert.equal((current.data as {context:{phase:string}}).context.phase,'output');
});

test('revoked shapes and frozen primary errors preserve primary plus owned cleanup identity', () => {
  const proxy = Proxy.revocable({},{});proxy.revoke();
  const primary = Object.freeze(Object.assign(new Error('primary IO error'),{data:proxy.proxy}));
  const first = errorDiagnostics(primary);
  assert.ok(first.errorId);
  assert.doesNotThrow(()=>appendHandlingError(primary,Object.assign(new Error('cleanup refused'),{code:'EPERM'})));
  const current=errorDiagnostics(primary);
  assert.equal(current.errorId,first.errorId);
  assert.equal(current.handlingErrors?.[0]?.code,'EPERM');
  assert.ok(current.handlingErrors?.[0]?.errorId);
  assert.ok(current.diagnosticLosses?.length);
  let reads=0;
  const handling=new Array(1);Object.defineProperty(handling,0,{get(){reads++;throw Error('legacy getter');}});
  const legacy=Object.assign(new Error('legacy primary'),{handlingErrors:handling});
  assert.doesNotThrow(()=>appendHandlingError(legacy,new Error('owned cleanup')));
  errorDiagnostics(legacy);errorDiagnostics(legacy);
  assert.equal(reads,1);
});

test('all handling identities precede ancillary data across the whole cause tree', () => {
  const source=Object.assign(new Error('source IO failure'),{data:Array.from({length:50},()=>Array.from({length:50},()=> 'extra'))});
  const primary=appendHandlingError(new Error('primary',{cause:source}),Object.assign(new Error('cleanup refused'),{code:'EPERM'}));
  const result=errorDiagnostics(primary);
  assert.equal(result.handlingErrors?.[0]?.code,'EPERM');
  assert.ok(result.handlingErrors?.[0]?.errorId);
  assert.equal(result.causes?.[0]?.message,'source IO failure');
  assert.ok(result.diagnosticLosses?.some(loss=>loss.reason==='dataLimit'));
});


test('a deep native chain keeps one already established occurrence across the visible budget', () => {
  let error: Error=new Error('native cause');
  for(let i=0;i<9;i++)error=new Error(`wrapper ${i}`,{cause:error});
  const first=errorDiagnostics(error),ids=new Set<string>();
  let node=first;
  for(let i=0;i<8;i++) {
    assert.ok(node.errorId);ids.add(node.errorId);
    node=node.causes![0]!;
  }
  assert.equal(ids.size,1);
  assert.equal(errorDiagnostics(error).errorId,first.errorId);
});
