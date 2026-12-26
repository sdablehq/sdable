import { accessSync, constants, statSync } from 'node:fs';
import { userInfo } from 'node:os';
import { isAbsolute, join } from 'node:path';

export function userShell(): string {
  if (process.platform === 'win32') {
    const roots = [process.env.ProgramW6432, process.env.ProgramFiles];
    for (const root of roots) {
      if (!root || !isAbsolute(root)) continue;
      const bash = join(root, 'Git', 'bin', 'bash.exe');
      if (statSync(bash, { throwIfNoEntry: false })?.isFile()) return bash;
    }
    throw new Error('This service uses POSIX scripts and requires Git Bash for Windows');
  }
  const shell = userInfo().shell;
  if (!shell || !isAbsolute(shell)) throw new Error('User login shell is invalid');
  shellArguments(shell, '');
  accessSync(shell, constants.X_OK);
  if (!statSync(shell).isFile()) throw new Error('User login shell is not a file');
  return shell;
}

export function shellArguments(shell: string, script: string): string[] {
  const name = shell.split(/[\\/]/).at(-1)?.toLowerCase();
  if (name === 'bash.exe') return ['--noprofile', '--norc', '-c', script];
  if (name === 'zsh' || name === 'bash') return ['-ilc', script];
  throw new Error('Unsupported Service shell, POSIX scripts require zsh or bash');
}

function scriptPath(path: string): string {
  return process.platform === 'win32' ? path.replaceAll('\\', '/') : path;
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
  const stage = (name: string) => `printf '%s' ${quote(name)} > ${quote(scriptPath(phaseFile))}`;
  const exports = Object.entries(environment).map(([name, value]) => {
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(name) || typeof value !== 'string') throw new Error(`Invalid environment variable: ${name}`);
    return `export ${name}=${quote(value)}`;
  }).join('\n');
  return `${stage('context')}\ncd ${quote(scriptPath(directory))} || exit $?\n${exports}\n${stage('setup')}\nif eval ${quote(setup || ':')}; then\n${stage('start')}\neval ${quote(start)}\nsdable_start_status=$?\nexit "$sdable_start_status"\nelse\nsdable_setup_status=$?\nprintf 'SDABLE_SERVICE_SETUP_FAILED:%s\\n' "$sdable_setup_status" >&2\nexit "$sdable_setup_status"\nfi\n`;
}

// One launch contract for Web and native Preview. Windows Host consumes a
// vector; project scripts still run through the selected POSIX shell.
export function loggedServiceCommand(logger: string, log: string, shell: string, script: string,
  platform: NodeJS.Platform = process.platform): string {
  const argv = [process.execPath, logger, log, shell, ...shellArguments(shell, script)];
  return platform === "win32" ? JSON.stringify(argv) : "exec " + argv.map(quote).join(" ");
}
