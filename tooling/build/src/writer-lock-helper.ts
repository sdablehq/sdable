import { spawnSync } from 'node:child_process';
import { join, resolve } from 'node:path';

const builtHelpers = new Map<string, string>();

export function buildWriterLock(root: string, { release = false }: { release?: boolean } = {}): string {
  const targetRoot = resolve(root, process.env.CARGO_TARGET_DIR ?? 'target');
  const profile = release ? 'release' : 'debug';
  const key = `${root}:${targetRoot}:${profile}`;
  const existing = builtHelpers.get(key);
  if (existing) return existing;
  const args = ['build', ...(release ? ['--release'] : []), '-p', 'sdable-core', '--bin', 'bundle-writer-lock'];
  const built = spawnSync('cargo', args, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
  if (built.error || built.status !== 0) {
    throw new Error(built.error?.message ?? built.stderr ?? 'Could not build writer lock helper');
  }
  const helper = join(targetRoot, profile, 'bundle-writer-lock');
  builtHelpers.set(key, helper);
  return helper;
}
