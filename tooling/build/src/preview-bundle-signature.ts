export interface PreviewBundleSignatureSource {
  id: string;
  version: string;
  protocolVersion: number;
  platform: string;
  arch: string;
  sizeBytes: number;
  sha256: string;
  entry: string;
}

export function signingPayload(bundle: PreviewBundleSignatureSource): string {
  return [
    "sdable-preview-bundle-v1",
    bundle.id,
    bundle.version,
    String(bundle.protocolVersion),
    bundle.platform,
    bundle.arch,
    String(bundle.sizeBytes),
    bundle.sha256,
    bundle.entry,
  ].join("\n");
}
