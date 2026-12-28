import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test, afterAll, beforeAll } from 'vitest';
import { appendHandlingError, errorDiagnostics } from '@sdable/node-operations/error-diagnostics';
import type { DiagnosticValue, ErrorDiagnostic } from '@sdable/node-operations/error-diagnostics';
import { withWriterLease } from '@sdable/node-operations/writer-lease';
import { executablePath } from '../../../../previews/tauri/src/application-identity.ts';
import { stagePreviewTauriRuntime } from '../../../../previews/tauri/scripts/stage-preview-tauri.ts';

let stagedRuntime: string;
let stagedPreview: string;
let stagedService: string;
beforeAll(async () => {
  stagedRuntime = mkdtempSync(join(tmpdir(), 'sdable-error-runtime-'));
  stagedPreview = join(stagedRuntime, 'preview-tauri');
  stagedService = join(stagedRuntime, 'service-bundle');
  mkdirSync(stagedPreview, { recursive: true });
  await stagePreviewTauriRuntime(stagedRuntime, { sourceRoot: process.cwd() });
});
afterAll(() => { if (stagedRuntime) rmSync(stagedRuntime, { recursive: true, force: true }); });

function firstDiagnostic(values: ErrorDiagnostic[] | undefined): ErrorDiagnostic {
  assert.ok(values?.[0]);
  return values[0];
}

function diagnosticRecord(value: DiagnosticValue | undefined): { [key: string]: DiagnosticValue } {
  assert.ok(value && typeof value === 'object' && !Array.isArray(value));
  return value;
}

test('worker diagnostic serialization retains source identity, context, and independent recovery failure', { timeout: 60_000 }, () => {
  const source = { code: 40001, message: 'Revision changed', data: { errorId: 'source-occurrence', context: { expected: 2, actual: 3 }, sources: [{ code: 21004, message: 'stale checkout' }] } };
  const operation = new Error('Could not show Preview', { cause: source });
  const recovery = new Error('Could not restore previous window', { cause: { code: 70002, message: 'Window closed', data: { errorId: 'recovery-occurrence', window: 'old' } } });
  const reported = Object.assign(new Error('Preview presentation failed', { cause: operation }), { handlingErrors: [recovery] });
  const diagnostic = JSON.parse(JSON.stringify(errorDiagnostics(reported)));
  assert.equal(diagnostic.causes[0].causes[0].code, 40001);
  assert.equal(diagnostic.errorId, 'source-occurrence');
  assert.equal(diagnostic.causes[0].errorId, 'source-occurrence');
  assert.equal(diagnostic.causes[0].causes[0].errorId, 'source-occurrence');
  assert.deepEqual(diagnostic.causes[0].causes[0].data.context, { expected: 2, actual: 3 });
  assert.equal(diagnostic.handlingErrors[0].causes[0].code, 70002);
  assert.equal(diagnostic.handlingErrors[0].causes[0].data.window, 'old');
  assert.ok(diagnostic.handlingErrors[0].errorId);
  assert.notEqual(diagnostic.handlingErrors[0].errorId, diagnostic.errorId);
  assert.equal(diagnostic.code, undefined, 'Node must not classify an untyped wrapper');
});

test('same Error object keeps one identity while independent failures differ', { timeout: 60_000 }, () => {
  const cause = new Error('source failed');
  const wrapper = new Error('operation failed', { cause });
  const first = errorDiagnostics(wrapper);
  const second = errorDiagnostics(wrapper);
  const independent = errorDiagnostics(new Error('source failed'));
  assert.equal(first.errorId, firstDiagnostic(first.causes).errorId);
  assert.equal(second.errorId, first.errorId);
  assert.notEqual(independent.errorId, first.errorId);
});

test('historical typed diagnostics without identity remain without identity', { timeout: 60_000 }, () => {
  const historical = { code: 40001, message: 'historical', data: { context: { revision: 1 } } };
  const diagnostic = errorDiagnostics(new Error('read historical failure', { cause: historical }));
  assert.equal(diagnostic.errorId, undefined);
  const cause = firstDiagnostic(diagnostic.causes);
  assert.equal(cause.errorId, undefined);
  assert.equal(diagnosticRecord(cause.data).errorId, undefined);
});

test('an untyped handling value becomes an independent owned failure', { timeout: 60_000 }, () => {
  const primary = new Error('primary');
  const diagnostic = errorDiagnostics(appendHandlingError(primary, 'cleanup failed'));
  assert.ok(diagnostic.errorId);
  const handling = firstDiagnostic(diagnostic.handlingErrors);
  assert.ok(handling.errorId);
  assert.notEqual(handling.errorId, diagnostic.errorId);
  assert.equal(firstDiagnostic(handling.causes).message, 'cleanup failed');
});

test('worker diagnostics safely bound cyclic causes and JSON data', { timeout: 60_000 }, () => {
  const failure = Object.assign(new Error('circular'), { data: { self: null as unknown } });
  failure.cause = failure;
  failure.data.self = failure.data;
  const diagnostic = errorDiagnostics(failure);
  assert.equal(firstDiagnostic(diagnostic.causes).message, 'Circular cause omitted');
  assert.equal(diagnosticRecord(diagnostic.data).self, '[Circular diagnostic data omitted]');
  assert.doesNotThrow(() => JSON.stringify(diagnostic));
});

test('worker diagnostics bound a very deep cause chain before identity discovery', { timeout: 60_000 }, () => {
  let failure = new Error('leaf');
  for (let depth = 0; depth < 20_000; depth += 1) failure = new Error(`wrapper ${depth}`, { cause: failure });
  let diagnostic: ErrorDiagnostic = { name: 'Error', message: '' };
  assert.doesNotThrow(() => { diagnostic = errorDiagnostics(failure); });
  assert.ok(diagnostic.errorId);
  for (let depth = 0; depth < 8; depth += 1) diagnostic = firstDiagnostic(diagnostic.causes);
  assert.equal(diagnostic.message, 'Further causes omitted');
});

test('worker fatal response keeps its text summary and structured diagnostics', { timeout: 60_000 }, () => {
  const legacy = [join(stagedPreview, 'worker.mjs'), 'invalid-endpoint', '42'];
  if (process.platform === 'win32') {
    const denied = spawnSync(process.execPath, legacy, {encoding:'utf8'});
    assert.equal(denied.status, 1);
    assert.match(JSON.parse(denied.stdout.trim()).error, /inherited Host channel/);
  }
  const frame = { protocolVersion:1, action:'connect', driverPid:42, nonce:'test', socket:'invalid-endpoint' };
  const child = process.platform === 'win32'
    ? spawnSync(process.execPath, [join(stagedPreview,'worker.mjs')], { input:JSON.stringify(frame)+'\n', encoding:'utf8' })
    : spawnSync(process.execPath, legacy, { encoding:'utf8' });
  assert.equal(child.status, 1);
  const response = JSON.parse(child.stdout.trim());
  assert.equal(response.protocolVersion, 1);
  assert.equal(response.fatal, true);
  assert.match(response.error, /Host-owned Cua endpoint/);
  assert.equal(response.diagnostics.message, response.error);
  assert.ok(response.diagnostics.errorId);
  assert.equal(response.diagnostics.code, undefined);
});

test('Service Bundle entry reports a failed request through the versioned diagnostic envelope', { timeout: 60_000 }, () => {
  const runDirectory = join(stagedRuntime, "attempts", "old::tauri");
  for (const protocolVersion of [0, 2]) {
    const child = spawnSync(process.execPath, [join(stagedService, 'entry.mjs')], {
      input: JSON.stringify({ protocolVersion, action: 'start', runDirectory, runtimeRoot: stagedRuntime }),
      encoding: 'utf8',
    });
    assert.equal(child.status, 1);
    const response = JSON.parse(child.stdout.trim());
    assert.equal(response.protocolVersion, 1);
    assert.match(response.error, /Unsupported Service Bundle protocol/);
    assert.equal(existsSync(runDirectory), false);
    assert.equal(response.diagnostics.message, response.error);
    assert.ok(response.diagnostics.errorId);
    assert.equal(response.diagnostics.code, undefined);
  }
});

test('writer lease reports body failure first and release failure as handling evidence', { timeout: 60_000 }, async t => {
  const directory = mkdtempSync(join(tmpdir(), 'sdable-writer-error-'));
  t.onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
  // The helper receives the target as argv[1]. Use it as a Node fixture on both platforms.
  const fixture = join(directory, 'lock-helper.mjs');
  writeFileSync(fixture, 'process.stdout.write("READY\\n");process.stdin.resume();process.stdin.on("end",()=>{process.stderr.write("release failed\\n");process.exit(23)});\n');
  const primary = new Error('body failed', { cause: new Error('original IO cause') });
  let caught: unknown;
  try { await withWriterLease(fixture, async () => { throw primary; }, { helperPath: process.execPath }); }
  catch (error) { caught = error; }
  assert.equal(caught, primary);
  const diagnostic = errorDiagnostics(caught);
  assert.equal(firstDiagnostic(diagnostic.causes).message, 'original IO cause');
  assert.match(firstDiagnostic(diagnostic.handlingErrors).message, /release failed/);
});

test('failed native process launch retains its OS error as a diagnostic cause', { timeout: 60_000 }, t => {
  const directory = mkdtempSync(join(tmpdir(), 'sdable-process-error-'));
  t.onTestFinished(() => rmSync(directory, { recursive: true, force: true }));
  const helper = join(directory, 'not-executable');
  writeFileSync(helper, '#!/bin/sh\nexit 0\n');
  chmodSync(helper, 0o644);
  let caught: unknown;
  try { executablePath(1, helper); }
  catch (error) { caught = error; }
  assert.ok(caught instanceof Error);
  const diagnostic = errorDiagnostics(caught);
  assert.match(diagnostic.message, /Could not read Tauri executable identity/);
  // Windows cannot resolve an extensionless script as a native executable.
  assert.equal(firstDiagnostic(diagnostic.causes).code, process.platform === 'win32' ? 'ENOENT' : 'EACCES');
});
