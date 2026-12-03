import { createHash, randomUUID } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync } from 'node:fs';
import { isAbsolute, join, relative, resolve, sep } from 'node:path';
import { publishBytes } from '@sdable/node-operations/publication';
import { appendHandlingError } from '@sdable/node-operations/error-diagnostics';
import { readTiltDistribution, tiltPreparationCleanupUnconfirmed, withTiltUpstream, type TiltUpstreamOptions } from '../../third-party/tilt/scripts/tilt-upstream.ts';
import { browserPreparationCommand } from './browser-chromium.ts';

export const tiltOwner = 'tilt' as const;
export const tiltDescriptorEnv = 'SDABLE_TEST_TILT_DESCRIPTOR';
export interface TiltMaterial { owner: typeof tiltOwner; archive: string; binary: string; directory: string }
export class TiltMaterialError extends Error {
  readonly code: string;
  readonly data = { owner: tiltOwner, stage: 'prepare' };
  constructor(cause: unknown) {
    super(cause instanceof Error ? cause.message : 'Tilt material preparation failed', { cause });
    this.name = cause instanceof Error && cause.name === 'AbortError' ? 'AbortError' : 'TiltMaterialError';
    this.code = this.name === 'AbortError' ? 'material_input_cancelled' : 'material_input_failed';
  }
}
export async function prepareTilt(root: string, options: Pick<TiltUpstreamOptions, 'signal' | 'cacheRoot' | 'fetchArchive'> = {}): Promise<{ roots: string[]; descriptorPath: string }> {
  root = realpathSync(root);
  const destination = join(root, '.runtime/test-inputs', randomUUID());
  const staging = destination + '.preparing';
  try {
    mkdirSync(staging, { recursive: true });
    return await withTiltUpstream({ root: join(root, 'third-party/tilt'), ...options, command: async (command, args, { signal, kind }) => {
      const timeout = AbortSignal.timeout(kind === 'version' ? 10_000 : 120_000);
      try {
        const stdout = await browserPreparationCommand(command, args, root, process.env, signal ? AbortSignal.any([signal, timeout]) : timeout);
        return { stdout, status: 0 };
      } catch (error) {
        if (timeout.aborted && !signal?.aborted) {
          const failure = new Error(`Tilt ${kind} command timed out`, { cause: error });
          if (error instanceof Error && 'handlingErrors' in error) Object.assign(failure, { handlingErrors: error.handlingErrors });
          throw failure;
        }
        throw error;
      }
    } }, async ({ directory, archive, distribution }) => {
      const payload = join(staging, tiltOwner);
      mkdirSync(payload);
      for (const name of ['tilt', 'LICENSE', 'README.md']) copyFileSync(join(directory, name), join(payload, name));
      const archiveName = `${distribution.archiveSha256}.tar.gz`;
      copyFileSync(archive, join(payload, archiveName));
      if (options.signal?.aborted) throw new DOMException('Material preparation cancelled', 'AbortError');
      renameSync(staging, destination);
      const selected = relative(root, join(destination, tiltOwner));
      const descriptorPath = join(relative(root, destination), 'tilt.json');
      const descriptor: TiltMaterial = { owner: tiltOwner, directory: selected, archive: join(selected, archiveName), binary: join(selected, 'tilt') };
      publishBytes(join(root, descriptorPath), JSON.stringify(descriptor) + '\n', { mode: 'createNew' });
      readTiltMaterial(root, descriptorPath);
      return { roots: [selected], descriptorPath };
    });
  } catch (error) {
    let failure: unknown = new TiltMaterialError(error);
    if (tiltPreparationCleanupUnconfirmed(error)) throw appendHandlingError(failure, Object.assign(new Error('Preserved Tilt provider material because process cleanup is unconfirmed'), { data: { staging, destination } }));
    for (const directory of [staging, destination]) try { rmSync(directory, { recursive: true, force: true }); } catch (cleanup) { failure = appendHandlingError(failure, cleanup); }
    throw failure;
  }
}
export function readTiltMaterial(root: string, descriptorPath: string): TiltMaterial {
  const base = realpathSync(root);
  const inside = (file: string) => {
    if (isAbsolute(file) || file.split(/[\\/]/).includes('..')) throw new Error('Tilt material path escapes source');
    const selected = realpathSync(resolve(base, file));
    if (!selected.startsWith(base + sep) || !statSync(selected).isFile()) throw new Error('Tilt material escapes source or is not a file');
    return selected;
  };
  const descriptor: TiltMaterial = JSON.parse(readFileSync(inside(relative(base, realpathSync(resolve(root, descriptorPath)))), 'utf8'));
  const distribution = readTiltDistribution(join(base, 'third-party/tilt'));
  if (descriptor.owner !== tiltOwner || typeof descriptor.directory !== 'string' || !descriptor.directory.startsWith('.runtime/test-inputs/') ||
      descriptor.binary !== join(descriptor.directory, 'tilt') || descriptor.archive !== join(descriptor.directory, `${distribution.archiveSha256}.tar.gz`)) throw new Error('Invalid Tilt material descriptor');
  for (const [file, expected] of [[descriptor.archive, distribution.archiveSha256], [descriptor.binary, distribution.binarySha256]]) {
    if (createHash('sha256').update(readFileSync(inside(file!))).digest('hex') !== expected) throw new Error('Tilt material checksum mismatch');
  }
  for (const name of ['LICENSE', 'README.md']) inside(join(descriptor.directory, name));
  return descriptor;
}
export function tiltEnvironment(root: string, descriptorPath: string, env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  readTiltMaterial(root, descriptorPath);
  return { ...env, [tiltDescriptorEnv]: resolve(root, descriptorPath) };
}
export async function ensureTilt(root: string, env: NodeJS.ProcessEnv = process.env): Promise<TiltMaterial> {
  let descriptor = env[tiltDescriptorEnv];
  if (!descriptor) {
    if (env.SDABLE_TEST_FROZEN_SOURCE) throw new Error('Frozen execution requires tilt material descriptor');
    descriptor = (await prepareTilt(root)).descriptorPath;
  }
  return readTiltMaterial(root, descriptor);
}
