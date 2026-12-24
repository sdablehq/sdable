import { nativeBuildTarget } from "./desktop-target.ts";
import { cpSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';
import { buildWriterLock } from './writer-lock-helper.ts';

export function stageBundleWriterLock(root: string, destination: string): void {
  const helper = buildWriterLock(root, { release: true });
  const host = nativeBuildTarget();
  const target = join(destination, 'bundle-writer-lock' + host.suffix);
  cpSync(helper, target);
  if (host.nodeOS !== 'darwin') return;
  const identity = process.env.SDABLE_PREVIEW_CODE_SIGN_IDENTITY ?? '-';
  const signed = spawnSync('/usr/bin/codesign', ['--force', '--sign', identity, target], {
    encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'],
  });
  if (signed.error || signed.status !== 0) {
    throw new Error(signed.error?.message ?? signed.stderr ?? 'Could not sign Bundle writer lock');
  }
}
