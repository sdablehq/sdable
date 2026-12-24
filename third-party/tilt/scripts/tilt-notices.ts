import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

interface TiltNoticeText { file: string; sha256: string; url: string; originalPath: string }
export interface TiltNoticeReplacement { path: string; version: string }
interface TiltNoticePackage { path: string; version: string; replacement?: TiltNoticeReplacement; texts: TiltNoticeText[] }
export interface TiltNoticeManifest {
  binarySha256: string;
  buildInfoSha256: string;
  vendorModulesSha256: string;
  packages: TiltNoticePackage[];
}
export interface ThirdPartyNoticeRecord {
  kind: string;
  name: string;
  version: string;
  replacement?: TiltNoticeReplacement;
  license: string;
  texts: string[];
  sources: Array<{ url: string; basis: string }>;
}

export function readTiltNotices(binaryPath: string, sourceRoot = fileURLToPath(new URL('..', import.meta.url)), windows = false): ThirdPartyNoticeRecord[] {
  const manifestBytes = readFileSync(join(sourceRoot, 'manifest.json'));
  const manifest = JSON.parse(manifestBytes.toString('utf8')) as TiltNoticeManifest;
  const verify = (path: string, expected: string): void => {
    const data = readFileSync(path);
    if (createHash('sha256').update(data).digest('hex') !== expected) throw new Error(`Tilt notice basis digest mismatch: ${path}`);
  };
  if (windows) {
    const delta = JSON.parse(readFileSync(join(sourceRoot, 'manifest.windows-x64.json'), 'utf8')) as {
      binarySha256: string; buildInfoSha256: string; excluded: string[]; additional: TiltNoticePackage[];
    };
    verify(binaryPath, delta.binarySha256);
    verify(join(sourceRoot, 'buildinfo.windows-x64.txt'), delta.buildInfoSha256);
    manifest.packages = manifest.packages.filter(item => !delta.excluded.includes(item.path)).concat(delta.additional);
  } else verify(binaryPath, manifest.binarySha256);
  verify(join(sourceRoot, 'buildinfo.txt'), manifest.buildInfoSha256);
  verify(join(sourceRoot, 'vendor-modules.txt'), manifest.vendorModulesSha256);
  return manifest.packages.map(pkg => {
    if (!pkg.texts.length) throw new Error(`Tilt dependency has no notice text: ${pkg.path}`);
    for (const text of pkg.texts) verify(join(sourceRoot, text.file), text.sha256);
    return {
      kind: 'go', name: pkg.path, version: pkg.version,
      ...(pkg.replacement ? { replacement: pkg.replacement } : {}),
      license: 'see original upstream texts',
      texts: pkg.texts.map(text => `third-party/tilt/${text.file}`),
      sources: pkg.texts.map(({ url, originalPath }) => ({ url, basis: originalPath })),
    };
  });
}
