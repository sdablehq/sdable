import { spawnSync } from 'node:child_process';
import { userInfo } from 'node:os';
import { isAbsolute } from 'node:path';
export function userShell(): string {
  const user = userInfo().username;
  if (!user) throw new Error('User identity is unavailable for shell discovery');
  const result = spawnSync('/usr/bin/dscl', ['.', '-read', `/Users/${user}`, 'UserShell'], { encoding: 'utf8', timeout: 5000 });
  if (result.error || result.status !== 0) throw new Error(`Could not resolve user login shell: ${result.error?.message ?? result.stderr}`, { cause: result.error });
  const shell = result.stdout.match(/^UserShell:\s*(\S+)\s*$/m)?.[1];
  if (!shell || !isAbsolute(shell)) throw new Error('User login shell is invalid');
  return shell;
}
export function shellArguments(shell: string, script: string): string[] {
  const name = shell.split('/').at(-1);
  if (name === 'zsh' || name === 'bash') return ['-ilc', script];
  throw new Error(`Unsupported Service shell ${name}; this Bundle currently supports zsh and bash`);
}
export function quote(value: string | number): string { return `'${String(value).replaceAll("'", "'\\''")}'`; }
export function executionScript({ setup = '', start, directory, environment = {}, phaseFile }: {
  setup?: string | null | undefined;
  start: string;
  directory: string;
  environment?: Record<string, string>;
  phaseFile: string;
}): string {
  if (typeof start !== 'string' || !start.trim()) throw new Error('Service Start is required');
  const stage = (name: string) => `printf '%s' ${quote(name)} > ${quote(phaseFile)}`;
  const exports = Object.entries(environment).map(([name, value]) => {
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(name) || typeof value !== 'string') throw new Error(`Invalid environment variable: ${name}`);
    return `export ${name}=${quote(value)}`;
  }).join('\n');
  return `${stage('context')}\ncd ${quote(directory)} || exit $?\n${exports}\n${stage('setup')}\nif eval ${quote(setup || ':')}; then\n${stage('start')}\neval ${quote(start)}\nsdable_start_status=$?\nexit "$sdable_start_status"\nelse\nsdable_setup_status=$?\nprintf 'SDABLE_SERVICE_SETUP_FAILED:%s\\n' "$sdable_setup_status" >&2\nexit "$sdable_setup_status"\nfi\n`;
}
