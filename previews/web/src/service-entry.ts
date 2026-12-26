import { existsSync } from 'node:fs';
import { userShell } from '@sdable/service-runtime/shell';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execute as dispatch } from '@sdable/service-runtime/dispatcher';
import { runBundleCli } from '@sdable/service-runtime/cli';
import type { BundleRequest, ServiceAdapter } from '@sdable/service-runtime/request';
import * as native from './native.ts';

const adapter: ServiceAdapter = {
  supports: (action, bundleId) => bundleId === 'web' && ['integration', 'probe', 'start', 'query', 'refresh'].includes(action),
  async execute(request) {
    if (request.action === 'integration') throw new Error('This Service has no integration planner');
    if (request.action === 'probe' || request.action === 'start') {
      let error: string | null = null;
      if (request.configuration.execution.kind === 'appleContainer') {
        const runner = join(dirname(fileURLToPath(import.meta.url)), '..', 'preview-host', 'sdable-preview-host');
        if (process.platform !== 'darwin' || !existsSync(runner)) error = 'Apple container runtime unavailable';
        else if (!request.hostKernel) error = 'Install the Kata kernel in Settings before starting an isolated Web service';
        else error = (await import('./container.ts')).probeKernel(runner, request.runtimeRoot, request.hostKernel);
      } else {
        try { userShell(); } catch (cause) { error = cause instanceof Error ? cause.message : 'POSIX service shell unavailable'; }
      }
      if (request.action === 'probe') return { ready: error === null, error };
      if (error) throw new Error(error);
    }
    if (request.configuration.execution.kind === 'appleContainer') {
      if (process.platform !== 'darwin') throw new Error('Apple container runtime unavailable');
      const container = await import('./container.ts');
      return container.execute(request);
    }
    if (request.action === 'start') return native.start(request, request.configuration);
    if (request.action === 'query' || request.action === 'refresh') return native.query(request);
    throw new Error(`Unsupported Service Bundle action ${request.action}`);
  },
};

export function execute(request: BundleRequest, options: { helperPath?: string } = {}): Promise<unknown> {
  return dispatch(request, adapter, { helperPath: options.helperPath ?? join(dirname(fileURLToPath(import.meta.url)), process.platform === 'win32' ? 'bundle-writer-lock.exe' : 'bundle-writer-lock') });
}

await runBundleCli(import.meta.url, execute);
