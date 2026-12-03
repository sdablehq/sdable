import { existsSync } from 'node:fs';
import { isAbsolute, join, relative, sep } from 'node:path';
import { withWriterLease } from '@sdable/node-operations/writer-lease';

function validateRunDirectory(directory: string, runtimeRoot: string): void {
  if (!isAbsolute(runtimeRoot)) throw new Error('Preview runtimeRoot must be absolute');
  const scope = relative(runtimeRoot, directory).split(sep).join('/');
  if (scope === '') return;
  if (!/^attempts\/[^/]+$/.test(scope)) throw new Error('Preview Run directory is outside its runtimeRoot');
}

export async function withRunOperation<T>(
  directory: string,
  body: () => T | Promise<T>,
  options: { runtimeRoot?: string; waitMs?: number; helperPath?: string } = {},
): Promise<T> {
  validateRunDirectory(directory, options.runtimeRoot ?? directory);
  return withWriterLease(join(directory, '.run-operation'), () => {
    if (existsSync(join(directory, 'operation.json')) || existsSync(join(directory, 'operation-recovery'))) {
      throw new Error('Retired Service operation receipt prevents this Bundle from writing');
    }
    return body();
  }, options);
}
