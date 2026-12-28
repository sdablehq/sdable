import { execFileSync, spawn } from 'node:child_process';
import { isAbsolute, join } from 'node:path';
import type { LocalEngine } from './isolated-instance.ts';

// Explicit Host provisioning only. No discovery of personal Docker contexts,
// default distributions, login profiles, or elevation as a fallback.
export function assertWindowsProvision(distribution: string) {
  if (
    process.platform !== 'win32' ||
    process.arch !== 'x64' ||
    !/^Sdable-P20-[a-f0-9]{7,32}$/.test(distribution)
  )
    throw new Error('Invalid isolated distribution');
}

export function windowsRootless(distribution: string) {
  assertWindowsProvision(distribution);
  const system = process.env.SystemRoot;
  if (!system || !isAbsolute(system)) throw new Error('Missing Windows system directory');
  const wsl = join(system, 'System32', 'wsl.exe');
  const prefix = [
    '-d',
    distribution,
    '-u',
    'preview',
    '--exec',
    '/usr/bin/env',
    '-i',
    'HOME=/home/preview',
    'PATH=/usr/bin:/bin',
    'XDG_RUNTIME_DIR=/run/user/1000',
  ];
  const invoke = (argv: string[], input?: Buffer) =>
    execFileSync(wsl, [...prefix, ...argv], {
      env: { SystemRoot: system },
      windowsHide: true,
      timeout: 15000,
      maxBuffer: 8 * 1024 * 1024,
      ...(input ? { input } : {}),
      stdio: ['pipe', 'pipe', 'pipe'],
    });
  const cli = ['/usr/bin/docker', '--host', 'unix:///run/user/1000/docker.sock'];
  const engine: LocalEngine = (args, input) => invoke([...cli, ...args], input);
  const uid = invoke(['/usr/bin/id', '-u']).toString().trim();
  const socket = invoke(['/usr/bin/stat', '-c', '%u:%F', '/run/user/1000/docker.sock']).toString().trim();
  if (uid !== '1000' || socket !== '1000:socket') throw new Error('Invalid isolated engine owner');
  const info = JSON.parse(engine(['info', '--format', '{{json .}}']).toString());
  if (
    info.CgroupVersion !== '2' ||
    info.CgroupDriver !== 'systemd' ||
    !info.MemoryLimit ||
    !info.PidsLimit ||
    !info.SecurityOptions?.includes('name=rootless') ||
    !info.SecurityOptions.some((s: string) => s.startsWith('name=seccomp,'))
  ) {
    throw new Error('Rootless Docker with delegated memory and PID limits is required');
  }
  return {
    engine,
    source(directory: string) {
      if (!/^[A-Za-z]:[\\/]/.test(directory)) throw new Error('Expected a local drive path');
      const source = invoke(['/usr/bin/wslpath', '-u', directory]).toString().trimEnd();
      if (!source.startsWith('/mnt/' + directory[0]!.toLowerCase() + '/'))
        throw new Error('Unexpected isolated mount');
      return source;
    },
    stream(args: string[]) {
      return spawn(wsl, [...prefix, ...cli, ...args], {
        env: { SystemRoot: system },
        windowsHide: true,
        stdio: ['pipe', 'pipe', 'pipe'],
      });
    },
  };
}
