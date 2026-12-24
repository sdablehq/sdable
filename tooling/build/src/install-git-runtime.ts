import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { spawnSync } from "node:child_process";
import {
  chmodSync, closeSync, copyFileSync, lstatSync, mkdirSync, mkdtempSync, openSync,
  readSync, readdirSync, readlinkSync, renameSync, rmSync, symlinkSync,
} from "node:fs";
import { dirname, join, resolve } from "node:path";

const machOMagics = new Set([0xfeedface, 0xfeedfacf, 0xcafebabe, 0xbebafeca, 0xcafebabf, 0xbfbafeca]);

export function installGitRuntime(source: string, destination: string): void {
  const parent = dirname(destination);
  mkdirSync(parent, { recursive: true });
  const staging = mkdtempSync(join(parent, ".git-install-"));
  try {
    copyTree(resolve(source), join(staging, "git"));
    if (pathExists(destination)) rmSync(destination, { recursive: true, force: true });
    renameSync(join(staging, "git"), destination);
  } finally {
    rmSync(staging, { recursive: true, force: true });
  }
}

export function signGitRuntime(runtimeRoot: string, identity?: string): void {
  const resolved = identity ?? resolveSigningIdentity();
  for (const path of machOFiles(runtimeRoot)) {
    signCode(path, resolved);
    verifyCode(path, ["--strict"]);
  }
}

export function signApplicationBundle(bundle: string, identity: string | undefined, entitlements: string): void {
  const resolved = identity ?? resolveSigningIdentity(bundle);
  // Re-signing after Git installation replaces the original Tauri signature.
  signCode(bundle, resolved, entitlements);
  verifyCode(bundle, ["--strict"]);
}

export function resolveSigningIdentity(bundle?: string): string {
  if (process.env.APPLE_SIGNING_IDENTITY) return process.env.APPLE_SIGNING_IDENTITY;
  if (!bundle) return "-";
  const described = spawnSync("/usr/bin/codesign", ["-dv", "--verbose=4", bundle], { encoding: "utf8" });
  const authority = `${described.stdout ?? ""}${described.stderr ?? ""}`
    .split("\n")
    .map(line => line.trim())
    .find(line => line.startsWith("Authority="))
    ?.slice("Authority=".length)
    .trim();
  return authority || "-";
}

function copyTree(source: string, destination: string): void {
  mkdirSync(destination, { recursive: true });
  for (const entry of readdirSync(source, { withFileTypes: true })) {
    const from = join(source, entry.name);
    const to = join(destination, entry.name);
    const metadata = lstatSync(from);
    if (metadata.isSymbolicLink()) {
      symlinkSync(readlinkSync(from), to);
    } else if (metadata.isDirectory()) {
      copyTree(from, to);
    } else if (metadata.isFile()) {
      copyFileSync(from, to);
      chmodSync(to, metadata.mode & 0o777);
    } else {
      throw new Error(`Managed Git runtime contains an unsupported entry: ${from}`);
    }
  }
}

function machOFiles(directory: string): string[] {
  const files: string[] = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) files.push(...machOFiles(path));
    else if (entry.isFile() && isMachO(path)) files.push(path);
  }
  return files;
}

function isMachO(path: string): boolean {
  const descriptor = openSync(path, "r");
  try {
    const header = Buffer.alloc(4);
    return readSync(descriptor, header, 0, 4, 0) === 4 &&
      (machOMagics.has(header.readUInt32BE(0)) || machOMagics.has(header.readUInt32LE(0)));
  } finally {
    closeSync(descriptor);
  }
}

function signCode(target: string, identity: string, entitlements?: string): void {
  const args = ["--force", "--sign", identity];
  if (identity !== "-") args.push("--options", "runtime", "--timestamp");
  if (entitlements) args.push("--entitlements", entitlements);
  args.push(target);
  const signed = spawnSync("/usr/bin/codesign", args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  if (signed.error || signed.status !== 0) {
    throw new Error(signed.error?.message ?? signed.stderr ?? `Could not sign ${target}`);
  }
}

function verifyCode(target: string, extra: string[]): void {
  const verified = spawnSync("/usr/bin/codesign", ["--verify", ...extra, target], {
    encoding: "utf8", stdio: ["ignore", "pipe", "pipe"],
  });
  if (verified.error || verified.status !== 0) {
    throw new Error(verified.error?.message ?? verified.stderr ?? `Invalid code signature for ${target}`);
  }
}

function pathExists(path: string): boolean {
  try {
    lstatSync(path);
    return true;
  } catch (error) {
    if (hasErrorCode(error, "ENOENT")) return false;
    throw error;
  }
}
