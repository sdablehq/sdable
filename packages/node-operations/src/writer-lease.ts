import { AsyncLocalStorage } from 'node:async_hooks';
import { spawn } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { appendHandlingError } from './error-diagnostics.ts';

const bundledHelper = join(dirname(fileURLToPath(import.meta.url)), process.platform === 'win32' ? 'bundle-writer-lock.exe' : 'bundle-writer-lock');

const helperContext = new AsyncLocalStorage<string>();

export function writerHelper(): string {
  return helperContext.getStore() ?? bundledHelper;
}

export async function withWriterLease<T>(
  targetFile: string,
  body: () => T | Promise<T>,
  { waitMs = 15000, helperPath = bundledHelper }: { waitMs?: number; helperPath?: string } = {},
): Promise<T> {
  mkdirSync(dirname(targetFile), { recursive: true });
  const child = spawn(helperPath, [targetFile, String(waitMs)], { stdio: ['pipe', 'pipe', 'pipe'] });
  let ready = false;
  let releasing = false;
  let output = '';
  let errorOutput = '';
  const acquired = new Promise<void>((resolve, reject) => {
    child.stdout.on('data', chunk => {
      output += chunk.toString();
      if (output.length > 64 || (output.includes('\n') && output !== 'READY\n')) {
        reject(new Error('Invalid Bundle writer lock handshake'));
      } else if (output === 'READY\n') {
        ready = true;
        resolve();
      }
    });
    child.stderr.on('data', chunk => { errorOutput = (errorOutput + chunk.toString()).slice(-4096); });
    child.once('error', reject);
    child.once('exit', (code, signal) => {
      if (!ready) reject(new Error(errorOutput.trim() || `Bundle writer lock exited before acquisition (${code ?? signal})`));
      else if (!releasing) {
        process.stderr.write('Bundle writer lease lost during an operation\n');
        process.exit(1);
      }
    });
  });
  try { await acquired; }
  catch (error) { child.kill(); throw error; }
  let outcome: { ok: true; value: T } | { ok: false; error: unknown };
  try { outcome = { ok: true, value: await helperContext.run(helperPath, body) }; }
  catch (error) { outcome = { ok: false, error }; }
  try {
    releasing = true;
    child.stdin.end();
    const code = await new Promise<number | null>((resolve, reject) => {
      if (child.exitCode !== null) return resolve(child.exitCode);
      child.once('error', reject);
      child.once('exit', resolve);
    });
    if (code !== 0) throw new Error(errorOutput.trim() || 'Bundle writer lock did not release cleanly');
  } catch (releaseError) {
    if (!outcome.ok) throw appendHandlingError(outcome.error, releaseError);
    throw releaseError;
  }
  if (!outcome.ok) throw outcome.error;
  return outcome.value;
}
