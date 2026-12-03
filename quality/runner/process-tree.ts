import type { ChildProcess } from "node:child_process";
import { failureProperty } from "../contracts/value.ts";

export function groupAlive(pid: number | undefined) {
  if (!pid || process.platform === "win32") return false;
  try { process.kill(-pid, 0); return true; }
  catch (error) { return failureProperty(error, "code") !== "ESRCH"; }
}

export function stopTree(child: ChildProcess, signal: NodeJS.Signals = "SIGTERM") {
  if (!child.pid) return;
  try { process.kill(-child.pid, signal); }
  catch { try { child.kill(signal); } catch {} }
}
