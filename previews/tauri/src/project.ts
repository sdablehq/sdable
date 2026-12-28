import { executableSuffix } from './platform.ts';
import { execFile } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export interface TauriProjectRequest {
  workspace: string;
  workingDirectory: string;
  environment?: Record<string, string> | undefined;
  timeoutMs?: number | undefined;
}

export interface TauriProject {
  projectRoot: string;
  applicationDirectory: string;
  frontendDirectory: string;
}

const executable = join(dirname(fileURLToPath(import.meta.url)), 'integration' + executableSuffix);
const directoryVariables = ['TAURI_APP_PATH', 'TAURI_FRONTEND_PATH', 'TAURI_CLI_CONFIG_DEPTH'];

async function call(request: TauriProjectRequest, operation: 'inspect' | 'resolve'): Promise<unknown> {
  const env = { ...process.env };
  for (const name of directoryVariables) {
    delete env[name];
    if (request.environment?.[name] !== undefined) env[name] = request.environment[name];
  }
  const output = await new Promise<string>((resolve, reject) => {
    const child = execFile(executable, operation === 'resolve' ? ['resolve'] : [], {
      env, windowsHide: true, encoding: 'utf8', timeout: Math.min(request.timeoutMs ?? 30_000, 30_000), maxBuffer: 8 * 1024 * 1024,
    }, (error, stdout, stderr) => {
      if (error) {
        Object.assign(error, { data: { operation, projectRoot: request.workspace,
          workingDirectory: request.workingDirectory, stderr: stderr.slice(0, 4096), stderrTruncated: stderr.length > 4096 } });
        reject(error);
      } else resolve(stdout);
    });
    child.stdin?.end(JSON.stringify({ protocolVersion: 1, projectRoot: request.workspace, workingDirectory: request.workingDirectory }));
  });
  return JSON.parse(output) as unknown;
}

export function inspectTauriProject(request: TauriProjectRequest): Promise<unknown> {
  return call(request, 'inspect');
}

export async function resolveTauriProject(request: TauriProjectRequest): Promise<TauriProject> {
  return await call(request, 'resolve') as TauriProject;
}
