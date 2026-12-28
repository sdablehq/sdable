import { readFileSync } from 'node:fs';
import { mkdir, mkdtemp, rename, rm, writeFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { sha256File } from '@sdable/build-tools/build-cache';
import { appendHandlingError, errorDiagnostics, hasErrorCode } from '@sdable/node-operations/error-diagnostics';

export interface TiltDistribution {
  version: string; archiveSha256: string; binarySha256: string; url: string; platform: string;
}
export function readTiltDistribution(root: string, platform = `${process.platform}-${process.arch}`): TiltDistribution {
  const windows = platform === 'win32-x64';
  if (!windows && platform !== 'darwin-arm64') throw new Error(`Unsupported managed Tilt platform: ${platform}; requires darwin-arm64 or win32-x64`);
  const distribution = JSON.parse(readFileSync(join(root, windows ? 'distribution.windows-x64.json' : 'distribution.json'), 'utf8')) as TiltDistribution;
  const { version, archiveSha256, binarySha256, url } = distribution;
  if (distribution.platform !== platform || !/^\d+\.\d+\.\d+$/.test(version) ||
      ![archiveSha256, binarySha256].every(value => /^[a-f0-9]{64}$/.test(value)) ||
      url !== `https://github.com/tilt-dev/tilt/releases/download/v${version}/tilt.${version}.${windows ? 'windows.x86_64.zip' : 'mac.arm64.tar.gz'}`) {
    throw new Error('Invalid managed Tilt distribution declaration');
  }
  return distribution;
}
export type TiltUpstreamCommand = (command: string, args: string[], options: { kind: 'extract' | 'version'; signal?: AbortSignal }) => Promise<{ stdout: string; status: number | null }>;
export interface TiltUpstreamOptions {
  root: string; command: TiltUpstreamCommand; cacheRoot?: string; platform?: string;
  fetchArchive?: typeof fetch; signal?: AbortSignal;
}
export const tiltPreparationCleanupUnconfirmed = (error: unknown): boolean => {
  const diagnostic = errorDiagnostics(error);
  return diagnostic.code === 'material_preparation_cleanup_unconfirmed' || Boolean(diagnostic.handlingErrors?.some(item => item.code === 'material_preparation_cleanup_unconfirmed'));
};
const aborted = (signal?: AbortSignal) => { if (signal?.aborted) throw new DOMException('Material preparation cancelled', 'AbortError'); };
export async function tiltFileMatches(path: string, expected: string): Promise<boolean> {
  try { return await sha256File(path) === expected; }
  catch (error) { if (hasErrorCode(error, 'ENOENT')) return false; throw error; }
}
export const defaultTiltCacheRoot = (homeRoot = homedir()): string =>
  process.platform === 'win32'
    ? join(process.env.LOCALAPPDATA ?? join(homeRoot, 'AppData', 'Local'), 'Sdable', 'tilt')
    : join(homeRoot, 'Library/Caches/Sdable-tilt');

export async function withTiltUpstream<T>({ root, command, cacheRoot = defaultTiltCacheRoot(), platform, fetchArchive = fetch, signal }: TiltUpstreamOptions,
  consume: (material: { distribution: TiltDistribution; directory: string; archive: string; binary: string }) => Promise<T>): Promise<T> {
  aborted(signal);
  const distribution = readTiltDistribution(root, platform);
  const { version, archiveSha256, binarySha256, url } = distribution;
  await mkdir(cacheRoot, { recursive: true });
  const temporary = await mkdtemp(join(cacheRoot, '.prepare-'));
  const windows = distribution.platform === 'win32-x64';
  const executable = windows ? 'tilt.exe' : 'tilt';
  const archive = join(cacheRoot, archiveSha256 + (windows ? '.zip' : '.tar.gz'));
  let failure: unknown;
  try {
    if (!await tiltFileMatches(archive, archiveSha256)) {
      const timeout = AbortSignal.timeout(120_000);
      const response = await fetchArchive(url, { signal: signal ? AbortSignal.any([signal, timeout]) : timeout });
      if (!response.ok) throw new Error(`Tilt download failed: HTTP ${response.status}`);
      const download = join(temporary, 'download.tar.gz');
      await writeFile(download, Buffer.from(await response.arrayBuffer()));
      aborted(signal);
      if (!await tiltFileMatches(download, archiveSha256)) throw new Error('Tilt archive checksum mismatch');
      await rename(download, archive);
    }
    aborted(signal);
    const options = signal ? { signal } : {};
    const tar = windows && process.platform === 'win32'
      ? join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe')
      : '/usr/bin/tar';
    const extraction = await command(tar, [windows ? '-xf' : '-xzf', archive, '-C', temporary, executable, 'LICENSE', 'README.md'], { kind: 'extract', ...options });
    if (extraction.status !== 0) throw new Error('Tilt extraction failed');
    aborted(signal);
    const binary = join(temporary, executable);
    if (!await tiltFileMatches(binary, binarySha256)) throw new Error('Tilt binary checksum mismatch');
    const probe = await command(binary, ['version'], { kind: 'version', ...options });
    if (probe.status !== 0 || !probe.stdout.startsWith(`v${version},`)) throw new Error('Tilt version probe failed');
    aborted(signal);
    return await consume({ distribution, directory: temporary, archive, binary });
  } catch (error) { failure = error; throw error; }
  finally {
    if (tiltPreparationCleanupUnconfirmed(failure)) {
      throw appendHandlingError(failure, Object.assign(new Error('Preserved Tilt preparation material because process cleanup is unconfirmed'), { data: { temporary } }));
    }
    try { await rm(temporary, { recursive: true, force: true }); }
    catch (cleanup) { throw failure ? appendHandlingError(failure, cleanup) : cleanup; }
  }
}
