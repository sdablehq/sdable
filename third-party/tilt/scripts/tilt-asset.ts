import { createHash } from 'node:crypto';

export interface TiltAsset {
  schemaVersion: 1; version: string; platform: 'darwin' | 'windows'; arch: 'aarch64' | 'x86_64';
  upstreamUrl: string; url: string; sizeBytes: number; sha256: string;
  binarySha256: string; entry: 'tilt' | 'tilt.exe'; requiredFiles: ['tilt' | 'tilt.exe', 'LICENSE', 'README.md'];
  noticesText: string; signature: string;
}
export function tiltAssetSigningPayload(asset: Omit<TiltAsset, 'signature'>): string {
  return ['sdable-tilt-asset-v1', '1', asset.version, asset.platform, asset.arch,
    asset.upstreamUrl, String(asset.sizeBytes), asset.sha256, asset.binarySha256,
    asset.entry, asset.requiredFiles.join(','), createHash('sha256').update(asset.noticesText).digest('hex')].join('\n');
}
