import { createServer } from 'node:net';
import type { AddressInfo } from 'node:net';
import { environment } from '@sdable/service-runtime/configuration';
import { parseEnvironment } from '@sdable/service-runtime/environment';
import type { ServiceAdapter, ServiceExecutionRequest } from '@sdable/service-runtime/request';
import type { CuaCall } from './cua-sdk.ts';
import type { PreviewProviderAction, PreviewProviderRequest, PreviewProviderResult } from './provider.ts';
import { inspectTauriProject } from './project.ts';

type ServicePreviewResult = PreviewProviderResult & { state?: 'starting' | 'ready' | 'stopping' | 'stopped' };

async function port(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve, reject) => { server.once('error', reject); server.listen(0, '127.0.0.1', resolve); });
  const value = (server.address() as AddressInfo).port;
  await new Promise<void>(resolve => server.close(() => resolve()));
  return value;
}

async function integration(request: ServiceExecutionRequest): Promise<unknown> {
  const response = await inspectTauriProject({ workspace: request.workspace,
    workingDirectory: request.configuration.workingDirectory,
    environment: parseEnvironment(request.configuration.environment) });
  return { workingDirectory: request.configuration.workingDirectory, response };
}

export function createTauriServiceAdapter(driverCall?: CuaCall): ServiceAdapter {
  return {
    supports: (action, bundleId) => bundleId === 'tauri' && ['integration', 'probe', 'start', 'query', 'refresh', 'computer', 'capture', 'nativeScope', 'nativeTool', 'releaseComputer', 'present'].includes(action),
    async execute(request) {
      if (request.action === 'integration') return integration(request);
      const windows = process.platform === 'win32' && process.arch === 'x64';
      const supported = windows || (process.platform === 'darwin' && process.arch === 'arm64');
      const unsupported = 'Native Preview requires Windows x64 or macOS arm64';
      if (request.action === 'probe') return { ready: supported, error: supported ? null : unsupported };
      if (!supported) throw new Error(unsupported);
      if (windows && !['start','query','refresh','nativeScope','present','releaseComputer'].includes(request.action)) {
        throw new Error('Windows control and capture require the private Host session');
      }
      const action = request.action === 'query' ? 'refresh' : request.action as PreviewProviderAction;
      const config = request.configuration;
      const payload: PreviewProviderRequest = {
        ...request.arguments, resourceContext: request.resourceContext, progressPath: request.progressPath,
        runtimeRoot: request.runtimeRoot, instanceKey: request.runId, worktreePath: request.workspace,
        workingDirectory: config.workingDirectory, setupCommand: config.setup, startCommand: config.start,
        environment: action === 'start' ? environment(config, request.dependencies ?? []) : {},
        timeoutSeconds: config.timeoutSeconds, windowTitle: `Sdable Preview ${request.runId}`,
      };
      if (action === 'start') { payload.webdriverPort = await port(); payload.frontendPort = await port(); }
      const provider = await import('./provider.ts');
      const result = await provider.execute(action, payload, driverCall) as ServicePreviewResult;
      if (['start', 'query', 'refresh'].includes(request.action)) {
        const preparing = result.observations?.some(value => value.health === 'webdriver-preparing');
        result.state = preparing ? 'starting' : result.endpoint ? 'ready' : 'stopped';
      }
      return result;
    },
  };
}
