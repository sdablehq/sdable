import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { repositoryRoot } from "../tooling/build/src/release/framework.ts";
import { checkSpecVersionFree } from "../tooling/build/src/release/spec-versions.ts";

const internalMaterialPrefixes = ["openspec/changes/archive", "prototypes", "docs/next", ".visualizations"];

export class PublicSourceExportError extends Error {
  readonly failures: readonly { message: string }[];
  constructor(failures: readonly { message: string }[]) {
    super(`公开源码导出被阻止：${failures.length} 项检查失败`);
    this.name = "PublicSourceExportError";
    this.failures = failures;
  }
}

export interface PublicSourceExport {
  tree: string;
  files: number;
  lockDigest: string;
}

interface ExportOptions {
  destination?: string;
}

function git(root: string, args: readonly string[], env?: NodeJS.ProcessEnv): string {
  return execFileSync("git", args, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
    env: { ...process.env, ...env },
  }).trim();
}

function sha256File(path: string): string {
  return `sha256:${createHash("sha256").update(readFileSync(path)).digest("hex")}`;
}

function assertIndexMatchesWorktree(root: string) {
  const unstaged = git(root, ["status", "--porcelain", "--untracked-files=no"])
    .split("\n")
    .filter(line => line.length > 1 && line[1] !== " ");
  if (unstaged.length) {
    throw new Error(`导出前存在未暂存改动；先暂存并重新运行。\n${unstaged.join("\n")}`);
  }
}

export function exportPublicSource(root: string = repositoryRoot, options: ExportOptions = {}): PublicSourceExport {
  const sourceFailures = checkSpecVersionFree(root).failures;
  if (sourceFailures.length) throw new PublicSourceExportError(sourceFailures);
  assertIndexMatchesWorktree(root);
  const sourceTree = git(root, ["write-tree"]);
  const work = mkdtempSync(join(tmpdir(), "sdable-public-source-"));
  try {
    const indexFile = join(work, "index");
    const indexEnv = { GIT_INDEX_FILE: indexFile };
    git(root, ["read-tree", sourceTree], indexEnv);
    git(root, ["rm", "-r", "--cached", "--quiet", "--ignore-unmatch", "--", ...internalMaterialPrefixes], indexEnv);
    const exportRoot = join(work, "tree");
    mkdirSync(exportRoot);
    git(root, ["checkout-index", "-a", "--prefix", `${exportRoot}/`], indexEnv);
    git(exportRoot, ["init", "-q"]);
    const exportFailures = checkSpecVersionFree(exportRoot).failures;
    if (exportFailures.length) throw new PublicSourceExportError(exportFailures);
    git(exportRoot, ["add", "-A"]);
    const tree = git(exportRoot, ["write-tree"]);
    const files = git(exportRoot, ["ls-files"]).split("\n").filter(Boolean);
    if (options.destination) {
      const destination = resolve(options.destination);
      mkdirSync(destination, { recursive: true });
      git(exportRoot, ["checkout-index", "-a", "--prefix", `${destination}/`]);
    }
    return {
      tree,
      files: files.length,
      lockDigest: sha256File(join(exportRoot, "release/storage-compatibility-lock.json")),
    };
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const destinationIndex = process.argv.indexOf("--output");
  const destination = destinationIndex === -1 ? undefined : process.argv[destinationIndex + 1];
  if (destinationIndex !== -1 && !destination) {
    console.error("--output 需要目标目录");
    process.exitCode = 1;
  } else {
    try {
      const options: ExportOptions = destination ? { destination } : {};
      console.log(JSON.stringify(exportPublicSource(repositoryRoot, options), null, 2));
    } catch (error) {
      console.error(error instanceof Error ? error.message : String(error));
      if (error instanceof PublicSourceExportError) {
        for (const failure of error.failures) console.error(failure.message);
      }
      process.exitCode = 1;
    }
  }
}
