import { EnvironmentInputError, parseEnvironment, dependencyReference } from './environment.ts';
import { configurationDescriptor, configurationSchema } from './configuration-schema.ts';
import type { BundleConfiguration } from './request.ts';
import { Ajv } from 'ajv';
import { isAbsolute, resolve, relative } from 'node:path';
export class ConfigurationRejection extends Error {}

export interface ServiceConfig {
  kind: 'web' | 'backend' | 'tauri';
  execution: { kind: 'hostProcess' | 'appleContainer'; imageReference?: string; workspaceTarget?: string };
  workingDirectory: string;
  setup?: string | null;
  start: string;
  environment: string;
  timeoutSeconds: number;
  port?: number;
  readiness?: { kind: 'http' | 'tcp'; path?: string };
}

export interface ServiceDependency { serviceId: string; state: string; endpoint?: string | null }

export function rejectRetiredApplicationPath(value: object): void {
  if (Object.hasOwn(value, "applicationBinaryPath")) throw new ConfigurationRejection("applicationBinaryPath has been removed; recreate the Service configuration without this field");
}
export const FORMAT_VERSION = 1;

export function legacyConfiguration(bundleId: string | undefined): BundleConfiguration {
  if (bundleId !== 'web' && bundleId !== 'tauri') throw new Error(`Unknown Service Bundle ${bundleId}`);
  const kinds: ServiceConfig['kind'][] = bundleId === 'tauri' ? ['tauri'] : ['backend', 'web'];
  return {
    bundleId, kinds,
    template: kind => template(kind as ServiceConfig['kind']),
    schema: () => configurationDescriptor(bundleId),
    validate(configuration, dependencyIds) {
      const config = configuration as ServiceConfig;
      const metadata = validate(config);
      if (!kinds.includes(config.kind)) throw new ConfigurationRejection('Configuration does not belong to this Bundle');
      if (dependencyIds) {
        for (const value of Object.values(parseEnvironment(config.environment))) {
          const reference = dependencyReference(value);
          if (reference && !dependencyIds.includes(reference.serviceId)) {
            throw new ConfigurationRejection(`Dependency ${reference.serviceId} is not declared`);
          }
        }
      }
      return metadata;
    },
  };
}
const ajv = new Ajv({ allErrors: true, strict: false });
const validators = {
  web: ajv.compile(configurationSchema('web')),
  tauri: ajv.compile(configurationSchema('tauri')),
};
export function validate(config: ServiceConfig): { presentation: 'nativeWindow' | 'embeddedWeb' | null; timeoutSeconds: number } {
  if (!config || typeof config !== 'object' || Array.isArray(config)) throw new ConfigurationRejection('Bundle configuration must be an object');
  rejectRetiredApplicationPath(config);
  const validator = validators[config.kind === 'tauri' ? 'tauri' : 'web'];
  if (!validator(config)) {
    const errors = validator.errors ?? [];
    const error = errors.find(item => item.keyword !== 'if') ?? errors[0];
    const missing = error?.params && 'missingProperty' in error.params ? error.params.missingProperty : undefined;
    const field = typeof missing === 'string' ? missing : error?.instancePath?.replaceAll('/', '.')?.slice(1) ?? 'configuration';
    const failure = Object.assign(new ConfigurationRejection(`Invalid Bundle configuration ${field}: ${error?.message}`), {
      data: { validationErrors: errors },
    });
    throw failure;
  }
  if (isAbsolute(config.workingDirectory) || config.workingDirectory.split(/[\\/]/).includes('..')) throw new ConfigurationRejection('Working directory must stay in the workspace');
  try { parseEnvironment(config.environment); }
  catch (error) {
    if (error instanceof EnvironmentInputError) throw new ConfigurationRejection(error.message, { cause: error });
    throw error;
  }
  return { presentation: config.kind === 'tauri' ? 'nativeWindow' : config.kind === 'web' ? 'embeddedWeb' : null, timeoutSeconds: config.timeoutSeconds };
}
export function environment(config: ServiceConfig, dependencies: ServiceDependency[]): Record<string, string> {
  return Object.fromEntries(Object.entries(parseEnvironment(config.environment)).map(([name, value]) => {
    const reference = dependencyReference(value);
    if (!reference) return [name, value];
    const endpoint = dependencies.find(d => d.serviceId === reference.serviceId && d.state === 'ready')?.endpoint;
    if (!endpoint) throw new Error(`Dependency ${reference.serviceId} is not ready`);
    const url = new URL(endpoint);
    return [name, reference.value === 'url' ? endpoint : reference.value === 'host' ? url.hostname : url.port];
  }));
}
// Select a default only for a newly created service. Stored configurations and
// frozen attempts retain their execution kind even when opened on another host.
export function template(kind: ServiceConfig['kind'], platform: NodeJS.Platform = process.platform): ServiceConfig {
  const tauri = kind === 'tauri';
  const backend = kind === 'backend';
  const local = tauri || platform === 'win32';
  const config: ServiceConfig = {
    kind,
    execution: local ? { kind: 'hostProcess' }
      : { kind: 'appleContainer', imageReference: 'docker.io/library/node:22-bookworm-slim', workspaceTarget: '/workspace' },
    workingDirectory: '.',
    setup: local ? 'pnpm install --frozen-lockfile' : 'corepack pnpm install --frozen-lockfile',
    start: tauri ? 'pnpm tauri dev'
      : local ? (backend ? 'pnpm dev' : 'pnpm dev --host 127.0.0.1 --port "$PORT" --strictPort')
      : backend ? 'corepack pnpm dev' : 'corepack pnpm dev --host 0.0.0.0',
    environment: '', timeoutSeconds: tauri ? 240 : 120,
  };
  if (!tauri) { config.port = backend ? 4000 : 5173; config.readiness = { kind: 'http', path: backend ? '/health' : '/' }; }
  validate(config);
  return config;
}
export function workspaceDirectory(workspace: string, directory: string): string {
  const target = resolve(workspace, directory);
  if (relative(workspace, target).startsWith('..') || isAbsolute(relative(workspace, target))) throw new Error('Service directory escapes workspace');
  return target;
}
