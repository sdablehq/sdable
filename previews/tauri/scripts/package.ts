import { cp } from 'node:fs/promises';
import { join } from 'node:path';
import { withBuildOwner } from '@sdable/build-tools/build-cache';
import { packagePreviewBundle } from '@sdable/build-tools/package-preview-bundle';
import { buildTauriPreview } from './stage-preview-tauri.ts';
import { productRoot, repositoryRoot, runtimeRoot, stageRoot, stageTauriNotices } from './composition.ts';
import { applicationBuildContextFromEnvironment } from '../../../tooling/build/src/application-build-context.ts';

const { context } = applicationBuildContextFromEnvironment();

await withBuildOwner(join(runtimeRoot, 'cache/build'), async () => {
  await buildTauriPreview(); await stageTauriNotices();
  await cp(join(runtimeRoot, 'notices'), join(stageRoot, 'third-party-notices'), { recursive: true });
  await packagePreviewBundle({ id: 'tauri', productManifest: join(productRoot, 'package.json'), stage: stageRoot,
    dist: join(runtimeRoot, 'dist'), cache: join(runtimeRoot, 'cache'), entry: 'preview-tauri/provider.mjs', protocolVersion: 1,
    signingKey: process.env.SDABLE_PREVIEW_SIGNING_KEY ?? join(repositoryRoot, '.runtime/preview-signing-private.pem'),
    trustedPublicKeyContent: context.configuration.delivery.publicKey,
    environment: context.environment, configurationDigest: context.inputDigest,
  });
});
