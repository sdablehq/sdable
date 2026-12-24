import { randomUUID } from 'node:crypto';
import {
  closeSync, constants, existsSync, fstatSync, fsyncSync, linkSync,
  lstatSync, openSync, renameSync, unlinkSync, writeSync,
} from 'node:fs';
import { dirname } from 'node:path';

function uncertain(error: unknown): unknown {
  if (error instanceof Error) Object.assign(error, { commitUncertain: true });
  return error;
}

function hasCode(error: unknown, code: string): boolean {
  return error instanceof Error && 'code' in error && error.code === code;
}

export function syncParent(path: string): void {
  const directory = openSync(dirname(path), 'r');
  try { fsyncSync(directory); }
  finally { closeSync(directory); }
}

function writeAll(fd: number, bytes: Buffer): void {
  for (let offset = 0; offset < bytes.length;) {
    const written = writeSync(fd, bytes, offset, bytes.length - offset);
    if (written <= 0) throw new Error('Publication made no write progress');
    offset += written;
  }
}

function regularTarget(path: string): boolean {
  try {
    if (!lstatSync(path).isFile()) throw new Error('Publication target is not a regular file');
    return true;
  } catch (error) {
    if (hasCode(error, 'ENOENT')) return false;
    throw error;
  }
}

type PublicationOptions = { mode?: 'replace' | 'createNew' };

export function publishBytes(path: string, value: string | Uint8Array, options: PublicationOptions = {}): void {
  publish(path, value, options, true);
}

export function publishBuildOutput(path: string, value: string | Uint8Array, options: PublicationOptions = {}): void {
  publish(path, value, options, process.platform !== 'win32');
}

function publish(path: string, value: string | Uint8Array, { mode = 'replace' }: PublicationOptions, durable: boolean): void {
  if (!['replace', 'createNew'].includes(mode)) throw new Error('Unknown publication mode');
  const existed = regularTarget(path);
  if (mode === 'replace' && !existed) throw new Error('Publication target is missing');
  if (mode === 'createNew' && existed) throw new Error('Publication target already exists');
  const bytes = Buffer.isBuffer(value) ? value : Buffer.from(value);
  const temporary = `${path}.${randomUUID()}.tmp`;
  const fd = openSync(temporary, 'wx', 0o600);
  let visible = false;
  let failure: unknown;
  try {
    try { writeAll(fd, bytes); fsyncSync(fd); }
    finally { closeSync(fd); }
    if (mode === 'createNew') linkSync(temporary, path);
    else renameSync(temporary, path);
    visible = true;
    if (mode === 'createNew') unlinkSync(temporary);
    if (durable) syncParent(path);
  } catch (error) {
    failure = visible ? uncertain(error) : error;
  }
  try { if (existsSync(temporary)) unlinkSync(temporary); }
  catch (error) { failure ??= visible ? uncertain(error) : error; }
  if (failure) throw failure;
}

export function appendBytes(path: string, value: string | Uint8Array): void {
  if (!regularTarget(path)) throw new Error('Append target is missing');
  const bytes = Buffer.isBuffer(value) ? value : Buffer.from(value);
  const fd = openSync(path, constants.O_WRONLY | constants.O_APPEND | constants.O_NOFOLLOW);
  let attempted = false;
  let failure: unknown;
  try {
    if (!fstatSync(fd).isFile()) throw new Error('Append target is not a regular file');
    attempted = true;
    writeAll(fd, bytes);
    fsyncSync(fd);
  } catch (error) {
    failure = attempted ? uncertain(error) : error;
  }
  try { closeSync(fd); }
  catch (error) { failure ??= attempted ? uncertain(error) : error; }
  if (failure) throw failure;
}
