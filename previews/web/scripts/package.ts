import { cp } from 'node:fs/promises';
import { join } from 'node:path';
import { withBuildOwner } from '@sdable/build-tools/build-cache';
import { packagePreviewBundle } from '@sdable/build-tools/package-preview-bundle';
import { buildWebPreview } from './build-preview-web.ts';
import { productRoot, repositoryRoot, runtimeRoot, stageRoot, stageWebNotices } from './composition.ts';
import { applicationBuildContextFromEnvironment } from '../../../tooling/build/src/application-build-context.ts';

const { context } = applicationBuildContextFromEnvironment();

await withBuildOwner(join(runtimeRoot, 'cache/build'), async () => {
  await buildWebPreview();
  await stageWebNotices();
  await cp(join(runtimeRoot, 'notices'), join(stageRoot, 'third-party-notices'), { recursive: true });
  await packagePreviewBundle({ id: 'web', productManifest: join(productRoot, 'package.json'), stage: stageRoot,
    dist: join(runtimeRoot, 'dist'), cache: join(runtimeRoot, 'cache'), entry: 'service-bundle/entry.mjs', protocolVersion: 1,
    signingKey: process.env.SDABLE_PREVIEW_SIGNING_KEY ?? join(repositoryRoot, '.runtime/preview-signing-private.pem'),
    trustedPublicKeyContent: context.configuration.delivery.publicKey,
    environment: context.environment, configurationDigest: context.inputDigest,
  });
});
