import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { publishBytes } from '@sdable/node-operations/publication';
import { quote } from '@sdable/service-runtime/shell';
import { resolveTauriProject, type TauriProjectRequest } from './project.ts';

interface TauriStartRequest extends TauriProjectRequest {
  startCommand: string;
  instanceKey: string;
  frontendPort: number;
}

export async function isolatedTauriStart(request: TauriStartRequest, directory: string) {
  if (!/(^|\s)tauri\s+dev(?:\s|$)/.test(request.startCommand)) {
    return { command: request.startCommand, environment: request.environment };
  }
  const project = await resolveTauriProject(request);
  const sourceConfigPath = join(project.applicationDirectory, 'tauri.conf.json');
  const sourceConfig = JSON.parse(readFileSync(sourceConfigPath, 'utf8')) as {
    identifier: string; build?: { beforeBuildCommand?: string | Record<string, unknown> };
  };
  const beforeBuildCommand = sourceConfig.build?.beforeBuildCommand;
  if (!beforeBuildCommand) {
    throw new Error('Tauri Preview requires build.beforeBuildCommand so each test can build an isolated frontend');
  }
  const beforeDevCommand = typeof beforeBuildCommand === 'string'
    ? { script: beforeBuildCommand, wait: true }
    : { ...beforeBuildCommand, wait: true };
  const configPath = join(directory, 'tauri.preview.conf.json');
  publishBytes(configPath, JSON.stringify({
    identifier: `${sourceConfig.identifier}.preview.p${createHash('sha256').update(request.instanceKey).digest('hex').slice(0, 16)}`,
    build: { devUrl: null, beforeDevCommand },
  }, null, 2), { mode: existsSync(configPath) ? 'replace' : 'createNew' });
  return {
    command: `${request.startCommand} --config ${quote(configPath)} --port ${request.frontendPort}`,
    environment: { ...request.environment,
      TAURI_APP_PATH: project.applicationDirectory, TAURI_FRONTEND_PATH: project.frontendDirectory },
  };
}
