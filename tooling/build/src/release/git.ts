import { spawnSync } from "node:child_process";

export interface ChangedPath { status: string; before?: string; after?: string }

export function git(root: string, args: string[]): Buffer {
  const result = spawnSync("git", args, { cwd: root, encoding: "buffer" });
  if (result.error || result.status !== 0) {
    throw new Error(`git ${args.join(" ")} failed: ${result.stderr?.toString() ?? result.error}`);
  }
  return result.stdout;
}

export function changedPaths(root: string, base: string): ChangedPath[] {
  const changes = parseNameStatus(git(root, ["diff", "--name-status", "-z", "--find-renames", base, "--"]));
  for (const path of git(root, ["ls-files", "--others", "--exclude-standard", "-z"]).toString().split("\0").filter(Boolean)) {
    changes.push({ status: "A", after: path });
  }
  return changes;
}

export function parseNameStatus(bytes: Buffer): ChangedPath[] {
  const tokens = bytes.toString().split("\0");
  const changes: ChangedPath[] = [];
  for (let index = 0; index < tokens.length && tokens[index];) {
    const status = tokens[index++]!;
    const before = tokens[index++]!;
    if (status.startsWith("R") || status.startsWith("C")) {
      changes.push({ status, before, after: tokens[index++]! });
    } else if (status === "D") {
      changes.push({ status, before });
    } else {
      changes.push({ status, after: before });
    }
  }
  return changes;
}

export function baseFile(root: string, base: string, path: string): string | undefined {
  const result = spawnSync("git", ["show", `${base}:${path}`], { cwd: root, encoding: "utf8" });
  if (result.status !== 0) return undefined;
  return result.stdout;
}
