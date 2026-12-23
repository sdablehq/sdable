import { lstatSync } from 'node:fs';
import { isAbsolute, join, relative, resolve, sep } from 'node:path';
import { withWriterLease } from '@sdable/node-operations/writer-lease';

export interface RunDirectoryAuthorization {
  readonly runtimeRoot: string;
  readonly runDirectory: string;
}

interface RunOperationOptions {
  runtimeRoot?: string;
  authorization?: RunDirectoryAuthorization;
  waitMs?: number;
  helperPath?: string;
}

function validateRunDirectory(directory: string, options: RunOperationOptions): void {
  const { authorization, runtimeRoot = authorization?.runtimeRoot ?? directory } = options;
  if (!isAbsolute(runtimeRoot) || !isAbsolute(directory) ||
      resolve(runtimeRoot) !== runtimeRoot || resolve(directory) !== directory) {
    throw new Error('Preview runtimeRoot and Run directory must be absolute and normalized');
  }
  const scope = relative(runtimeRoot, directory);
  const parts = scope ? scope.split(sep) : [];
  const allowed = authorization
    ? scope !== '' && authorization.runtimeRoot === runtimeRoot && authorization.runDirectory === directory
    : scope === '' || (parts.length === 2 && parts[0] === 'attempts');
  if (isAbsolute(scope) || parts.includes('..') || !allowed) {
    throw new Error('Preview Run directory is outside its authorized runtimeRoot');
  }
  let current = runtimeRoot;
  for (const component of ['', ...parts]) {
    current = join(current, component);
    const info = lstatSync(current, { throwIfNoEntry: false });
    if (info && !info.isDirectory()) throw new Error('Preview Run directory is redirected or not a directory');
  }
  for (const name of ['.run-operation.lock', 'phase']) {
    const info = lstatSync(join(directory, name), { throwIfNoEntry: false });
    if (info && (!info.isFile() || info.nlink !== 1)) throw new Error('Preview Run file is redirected');
  }
}

export async function withRunOperation<T>(
  directory: string,
  body: () => T | Promise<T>,
  options: RunOperationOptions = {},
): Promise<T> {
  validateRunDirectory(directory, options);
  return withWriterLease(join(directory, '.run-operation'), () => {
    validateRunDirectory(directory, options);
    if (['operation.json', 'operation-recovery'].some(name => lstatSync(join(directory, name), { throwIfNoEntry: false }))) {
      throw new Error('Retired Service operation receipt prevents this Bundle from writing');
    }
    return body();
  }, options);
}
