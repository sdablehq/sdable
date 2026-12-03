import { mkdir, rm } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { withBuildOwner } from '@sdable/build-tools/build-cache';
import { stageBundleWriterLock } from '@sdable/build-tools/stage-bundle-writer-lock';
import { repositoryRoot, runtimeRoot, stageRoot, stageWebService } from './composition.ts';
import { stageWebPreviewRuntime } from './stage-web-preview-runtime.ts';
import { installPreviewBrowser } from './install-preview-browser.ts';
import { stagePreviewCapture } from './stage-preview-capture.ts';

export async function buildWebPreview(): Promise<void> {
  await rm(stageRoot, { recursive: true, force: true }); await mkdir(stageRoot, { recursive: true });
  await stageWebPreviewRuntime();
  await stageWebService();
  stageBundleWriterLock(repositoryRoot, join(stageRoot, 'service-bundle'));
  installPreviewBrowser();
  await stagePreviewCapture();
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await withBuildOwner(join(runtimeRoot, 'cache/build'), buildWebPreview);
}
