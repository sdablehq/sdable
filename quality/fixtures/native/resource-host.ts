import { test as base, inject } from 'vitest';
import { resolve, join } from 'node:path';
import { prepareProduct, productMaterialFromEnvironment, readProductMaterial, productDescriptorEnv } from '../../material-inputs/product-materials.ts';
import { prepareResourceFromHost } from './resource-owner.ts';

export type PrepareResource = (runtimeRoot: string, workspace: string, attemptId: string, serviceId: string, options?: { runtimeRevision?: number; runGeneration?: string }) => ReturnType<typeof prepareResourceFromHost>;
export const test = base
  .extend('resourceHost', { scope: 'file' }, async ({}, { onCleanup }) => {
    const controller = new AbortController(); onCleanup(() => controller.abort());
    const root = resolve(inject('repositoryRoot'));
    const bound = JSON.parse(process.env[productDescriptorEnv] ?? '{}')['resource-host'];
    if (!bound && process.env.SDABLE_TEST_FROZEN_SOURCE) throw new Error('Frozen execution requires resource-host descriptor');
    const descriptor = bound ? productMaterialFromEnvironment('resource-host', process.env, root) : readProductMaterial(root, (await prepareProduct(root, 'resource-host', AbortSignal.any([controller.signal, AbortSignal.timeout(600_000)]))).descriptorPath, 'resource-host');
    return join(root, descriptor.paths['resource-host']!);
  })
  .extend('preparedResource', async ({ resourceHost }): Promise<PrepareResource> => {
    return (runtimeRoot, workspace, attemptId, serviceId, options = {}) =>
      prepareResourceFromHost({ runtimeRoot, workspace, attemptId, serviceId, resourceHostPath: resourceHost, ...options });
  });
