import { executableSuffix } from './platform.ts';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execute as dispatch } from '@sdable/service-runtime/dispatcher';
import { runBundleCli } from '@sdable/service-runtime/cli';
import type { BundleRequest } from '@sdable/service-runtime/request';
import type { CuaCall } from './cua-sdk.ts';
import { createTauriServiceAdapter } from './service-adapter.ts';

export function execute(request: BundleRequest, driverCall?: CuaCall, options: { helperPath?: string } = {}): Promise<unknown> {
  return dispatch(request, createTauriServiceAdapter(driverCall), { helperPath: options.helperPath ?? join(dirname(fileURLToPath(import.meta.url)), 'bundle-writer-lock' + executableSuffix) });
}

await runBundleCli(import.meta.url, execute);
