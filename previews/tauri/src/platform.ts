import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { userShell } from '@sdable/service-runtime/shell';
import { localWebDriverPort } from './application-identity.ts';
import { readWindowsStatus } from './windows-status.ts';

export const privateControl = process.platform === 'win32';
export const executableSuffix = privateControl ? '.exe' : '';
export const supportsForeground = process.platform === 'darwin';
const supported = (privateControl && process.arch === 'x64') || (supportsForeground && process.arch === 'arm64');
const unsupported = 'Native Preview requires Windows x64 or macOS arm64';

export function launchProbe() {
  if (!supported) return { ready: false, error: unsupported };
  try {
    userShell();
    return { ready: true, error: null };
  } catch (cause) {
    return { ready: false, error: cause instanceof Error ? cause.message : 'Service shell unavailable' };
  }
}

export function requireAction(action: string) {
  if (!supported) throw new Error(unsupported);
  if (privateControl && !['start', 'query', 'refresh', 'nativeScope', 'present', 'releaseComputer'].includes(action)) {
    throw new Error('Windows control and capture require the private Host session');
  }
  if (action === 'start') {
    const { error } = launchProbe();
    if (error) throw new Error(error);
  }
}

export function readinessEnvironment(port: number) {
  return { [privateControl ? 'SDABLE_PREVIEW_READY_PORT' : 'TAURI_WEBDRIVER_PORT']: String(port) };
}

export async function webdriverReady(endpoint: string): Promise<boolean> {
  if (privateControl) {
    return readWindowsStatus(localWebDriverPort(endpoint));
  }
  try {
    const response = await fetch(`${endpoint}/status`, { redirect:'error', signal: AbortSignal.timeout(750) });
    return response.ok;
  } catch {
    return false;
  }
}

export function prepareIdentity(directory: string, remaining: () => number) {
  const providerDirectory = dirname(fileURLToPath(import.meta.url));
  const packagedIdentityPath = join(providerDirectory, "process-path");
  const processIdentityPath = existsSync(packagedIdentityPath) ? packagedIdentityPath : join(directory, "process-path");
  if (!privateControl && !existsSync(processIdentityPath)) {
    const compile = spawnSync("/usr/bin/swiftc", [join(providerDirectory, "process-path.swift"), "-o", processIdentityPath], { encoding: "utf8", timeout: remaining() });
    if (compile.error || compile.status !== 0) throw new Error(`Could not compile Tauri process identity adapter: ${compile.error?.message ?? compile.stderr}`, { cause: compile.error });
  }
  return processIdentityPath;
}
