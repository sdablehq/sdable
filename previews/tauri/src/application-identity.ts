import { existsSync } from "node:fs";
import { dirname, isAbsolute, join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import {
  groupMembers, listenerGeneration,
  type ProcessGroupRecord,
  type ProcessMember,
} from "@sdable/service-runtime/process-group";

const directory = dirname(fileURLToPath(import.meta.url));

export function localWebDriverPort(endpoint: string): number {
  const url = new URL(endpoint);
  if (url.protocol !== "http:" || url.hostname !== "127.0.0.1" || !url.port || url.username || url.password || url.search || url.hash || url.pathname !== "/") {
    throw new Error("Tauri WebDriver endpoint must be an allocated local IPv4 port");
  }
  return Number(url.port);
}

function listenerPids(endpoint: string): number[] {
  const port = localWebDriverPort(endpoint);
  const result = spawnSync("/usr/sbin/lsof", ["-nP", `-i4TCP:${port}`, "-sTCP:LISTEN", "-Fp"], { encoding: "utf8", timeout: 2000 });
  if (result.error || (result.status !== 0 && !(result.status === 1 && !result.stdout && !result.stderr))) {
    throw new Error(`Could not inspect Tauri WebDriver listener: ${result.error?.message ?? result.stderr ?? result.status}`, { cause: result.error });
  }
  const lines = result.stdout.trim().split(/\r?\n/).filter(Boolean);
  if (lines.some(line => !/^(p[1-9]\d*|f\d+)$/.test(line))) throw new Error("Invalid Tauri WebDriver listener identity");
  return [...new Set(lines.filter(line => line.startsWith("p")).map(line => Number(line.slice(1))))];
}

export function executablePath(pid: number, helper = join(directory, "process-path")): string {
  if (!existsSync(helper)) throw new Error("Tauri Bundle process identity helper is unavailable");
  const result = spawnSync(helper, [String(pid)], { encoding: "utf8", timeout: 2000 });
  if (result.error || result.status !== 0) throw new Error(`Could not read Tauri executable identity: ${result.error?.message ?? result.stderr}`, { cause: result.error });
  const value: unknown = JSON.parse(result.stdout);
  const path = value !== null && typeof value === "object" && "executablePath" in value
    ? value.executablePath : undefined;
  if (typeof path !== "string" || !isAbsolute(path) || !existsSync(path)) throw new Error("Tauri executable identity is unavailable");
  return path;
}

export function discoverApplication(
  record: ProcessGroupRecord,
  endpoint: string,
  { required = true, helperPath = join(directory, "process-path") }: {
    required?: boolean;
    helperPath?: string;
  } = {},
): { pid: number; executablePath: string; started?: string } | null {
  if (process.platform === "win32") {
    const identity = listenerGeneration(record, localWebDriverPort(endpoint), true);
    if (identity === null) {
      if (required) throw new Error("Tauri WebDriver listener is unavailable");
      return null;
    }
    if (!isAbsolute(identity.executablePath) || !existsSync(identity.executablePath)) {
      throw new Error("Tauri executable identity is unavailable");
    }
    return identity;
  }
  const pids = listenerPids(endpoint);
  const member = selectApplicationOwner(pids, groupMembers(record), required);
  if (!member) return null;
  const pid = member.pid;
  let path: string;
  try { path = executablePath(pid, helperPath); }
  catch (error) {
    if (!required && listenerPids(endpoint).length === 0) return null;
    throw error;
  }
  const current = groupMembers(record).find(member => member.pid === pid);
  const listeners = listenerPids(endpoint);
  if (!current || current.started !== member.started || listeners.length !== 1 || listeners[0] !== pid) {
    if (!required && listeners.length === 0) return null;
    throw new Error("Tauri WebDriver application identity changed during discovery");
  }
  return { pid, executablePath: path };
}

export function selectApplicationOwner(
  pids: number[],
  members: ProcessMember[],
  required = true,
): ProcessMember | null {
  if (pids.length === 0) {
    if (!required) return null;
    throw new Error("Tauri WebDriver listener is unavailable");
  }
  if (pids.length !== 1) throw new Error("Tauri WebDriver listener identity is ambiguous");
  const member = members.find(member => member.pid === pids[0]);
  if (!member) throw new Error("Tauri WebDriver listener is outside the managed process group");
  return member;
}
