import { spawn } from 'node:child_process';
import { closeSync, openSync, writeSync, renameSync, statSync, readSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
export const LOG_LIMIT = 2 * 1024 * 1024;
export function boundedWriter(path: string): { write(bytes: Buffer): void; close(): void } {
  let file = openSync(path, 'a');
  let size = statSync(path).size;
  return {
    write(bytes: Buffer) {
      for (let offset = 0; offset < bytes.length;) {
        if (size >= LOG_LIMIT) {
          closeSync(file);
          renameSync(path, `${path}.1`);
          file = openSync(path, 'w');
          size = 0;
        }
        const count = Math.min(bytes.length - offset, LOG_LIMIT - size);
        writeSync(file, bytes, offset, count);
        offset += count;
        size += count;
      }
    },
    close() { closeSync(file); },
  };
}
export function logTail(path: string, lines = 400): string {
  let file: number;
  try { file = openSync(path, 'r'); }
  catch (error) { if (error instanceof Error && 'code' in error && error.code === 'ENOENT') return ''; throw error; }
  try {
    const size = statSync(path).size;
    const bytes = Buffer.alloc(Math.min(size, 256 * 1024));
    const count = readSync(file, bytes, 0, bytes.length, Math.max(0, size - bytes.length));
    return bytes.subarray(0, count).toString('utf8').split(/\r?\n/).slice(-Math.max(1, Math.min(lines, 5000))).join('\n');
  } finally { closeSync(file); }
}
if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [logPath, command] = process.argv.slice(2);
  if (!logPath || !command) throw new Error('Runtime log supervisor requires log path and command');
  const writer = boundedWriter(logPath);
  const child = spawn(command, process.argv.slice(4), { stdio: ['ignore', 'pipe', 'pipe'] });
  if (!child.stdout || !child.stderr) throw new Error('Runtime log streams are unavailable');
  child.stdout.on('data', (bytes: Buffer) => writer.write(bytes));
  child.stderr.on('data', (bytes: Buffer) => writer.write(bytes));
  child.on('error', (error) => { writer.write(Buffer.from(error.message)); });
  child.on('close', (code) => { writer.close(); process.exitCode = code ?? 1; });
}
