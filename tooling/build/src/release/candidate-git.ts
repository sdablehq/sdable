import { spawnSync } from "node:child_process";
import { ReleaseCandidateError } from "./candidate.ts";
import { applyReleaseUpdates, type ReleaseUpdate } from "./updates.ts";
import type { ReleaseTag } from "./candidate.ts";

const candidateTrailer = "Sdable-Release-Candidate: ";
const baseTrailer = "Sdable-Release-Candidate-Base: ";
const notesTrailer = "Sdable-Release-Notes-Input: ";
const manualTrailer = "Sdable-Release-Candidate-Manual: ";
const botIdentity = ["-c", "user.name=Sdable Release", "-c", "user.email=release@sdable.invalid"];

export interface GitOutput {
  readonly status: number;
  readonly stdout: string;
  readonly stderr: string;
}

export function runGit(root: string, args: readonly string[], options: { allowFailure?: boolean; env?: NodeJS.ProcessEnv } = {}): GitOutput {
  const result = spawnSync("git", args, { cwd: root, encoding: "utf8", env: { ...process.env, ...options.env } });
  if (result.error) throw new ReleaseCandidateError("git_unavailable", `git ${args.join(" ")}: ${result.error.message}`, { args });
  const output = { status: result.status ?? 1, stdout: result.stdout ?? "", stderr: result.stderr ?? "" };
  if (output.status !== 0 && !options.allowFailure) {
    throw new ReleaseCandidateError("git_failed", `git ${args.join(" ")}: ${output.stderr.trim() || output.status}`, { args, status: output.status });
  }
  return output;
}

function text(root: string, args: readonly string[]): string {
  return runGit(root, args).stdout.trim();
}

export function currentCommit(root: string, ref = "HEAD"): string {
  return text(root, ["rev-parse", ref]);
}

export function fileAtRef(root: string, ref: string, path: string): string | undefined {
  const result = runGit(root, ["show", `${ref}:${path}`], { allowFailure: true });
  return result.status === 0 ? result.stdout : undefined;
}

export function rootCommit(root: string, targetRef: string): string {
  const roots = text(root, ["rev-list", "--max-parents=0", targetRef]).split("\n").filter(Boolean);
  const [firstRoot] = roots;
  if (roots.length !== 1 || !firstRoot) {
    throw new ReleaseCandidateError("ambiguous_root", `${targetRef}: 需要唯一公开源码起始提交，实际 ${roots.length} 个`, { roots });
  }
  return firstRoot;
}

export function releaseTags(root: string, targetRef: string): ReleaseTag[] {
  const lines = text(root, ["for-each-ref", `--merged=${targetRef}`, "--format=%(refname:short)%09%(objecttype)%09%(objectname)%09%(*objectname)", "refs/tags"])
    .split("\n").filter(Boolean);
  return lines.map(line => {
    const [name, type, object, peeled] = line.split("\t");
    const sha = type === "tag" ? peeled : object;
    if (!name || !sha) throw new ReleaseCandidateError("invalid_tag", `无法解析标签：${line}`);
    return { name, sha };
  });
}

export function commitSubjects(root: string, from: string | undefined, targetRef: string, includeStart = false): string[] {
  const range = includeStart || !from ? [targetRef] : [`${from}..${targetRef}`];
  return text(root, ["log", "--format=%s", ...range]).split("\n").filter(Boolean);
}

export function commitCount(root: string, from: string | undefined, targetRef: string, includeStart = false): number {
  return commitSubjects(root, from, targetRef, includeStart).length;
}

interface MachineRecord {
  readonly notesKey?: string;
  readonly sha: string;
  readonly base?: string;
  readonly manualPaths: readonly string[];
}

function parseManualPaths(value: string): string[] {
  let parsed: unknown;
  try {
    parsed = JSON.parse(value);
  } catch (error) {
    throw new ReleaseCandidateError("invalid_candidate_record", "候选提交的人工修订记录无法解析", { value }, { cause: error });
  }
  if (!Array.isArray(parsed)) throw new ReleaseCandidateError("invalid_candidate_record", "候选提交的人工修订记录不是数组");
  const paths: string[] = [];
  for (const item of parsed) {
    if (typeof item !== "string") throw new ReleaseCandidateError("invalid_candidate_record", "候选提交的人工修订路径无效");
    paths.push(item);
  }
  return paths;
}

function machineRecord(root: string, ref: string, product: string): MachineRecord | undefined {
  const log = runGit(root, ["log", "--format=%H%x1f%B%x1e", ref]).stdout;
  for (const entry of log.split("\x1e")) {
    if (!entry.trim()) continue;
    const [sha, message = ""] = entry.trim().split("\x1f");
    if (!sha) continue;
    const lines = message.split("\n").map(line => line.trim());
    if (lines.includes(`${candidateTrailer}${product}`)) {
      const base = lines.find(line => line.startsWith(baseTrailer))?.slice(baseTrailer.length);
      const notesKey = lines.find(line => line.startsWith(notesTrailer))?.slice(notesTrailer.length);
      const manual = lines.find(line => line.startsWith(manualTrailer));
      return {
        sha,
        ...(base ? { base } : {}),
        ...(notesKey ? { notesKey } : {}),
        manualPaths: manual ? parseManualPaths(manual.slice(manualTrailer.length)) : [],
      };
    }
  }
  return undefined;
}

function hasOriginRemote(root: string): boolean {
  return runGit(root, ["remote", "get-url", "origin"], { allowFailure: true }).status === 0;
}

function branchExistsRemotely(root: string, branch: string): boolean {
  if (!hasOriginRemote(root)) return false;
  return runGit(root, ["ls-remote", "--heads", "origin", `refs/heads/${branch}`], { allowFailure: true }).stdout.trim().length > 0;
}

function localBranchExists(root: string, branch: string): boolean {
  return runGit(root, ["show-ref", "--verify", "--quiet", `refs/heads/${branch}`], { allowFailure: true }).status === 0;
}

export function candidateBranchExists(root: string, branch: string): boolean {
  return branchExistsRemotely(root, branch) || localBranchExists(root, branch);
}

function changedPaths(root: string, from: string, to: string): string[] {
  return runGit(root, ["diff", "--name-only", `${from}..${to}`]).stdout.split("\n").filter(Boolean);
}

export interface CandidateBranchResult {
  readonly branch: string;
  readonly head: string;
  readonly previousBase?: string;
  readonly manualPaths: readonly string[];
  readonly appliedPaths: readonly string[];
  readonly merged: boolean;
  readonly machineCommit: string;
}

interface BranchInput {
  readonly root: string;
  readonly branch: string;
  readonly product: string;
  readonly targetRef: string;
  readonly targetSha: string;
}

export function checkoutCandidate(input: BranchInput) {
  const { root, branch, product, targetRef, targetSha } = input;
  if (branchExistsRemotely(root, branch)) {
    runGit(root, ["fetch", "origin", `refs/heads/${branch}:refs/remotes/origin/${branch}`]);
    runGit(root, ["checkout", "-B", branch, `origin/${branch}`]);
  } else if (localBranchExists(root, branch)) {
    runGit(root, ["checkout", branch]);
  } else {
    runGit(root, ["checkout", "-B", branch, targetRef]);
  }
  const record = machineRecord(root, "HEAD", product);
  const active = record && runGit(root, ["merge-base", "--is-ancestor", record.sha, targetSha], { allowFailure: true }).status !== 0
    ? record
    : undefined;
  const manualPaths = new Set(active?.manualPaths ?? []);
  if (active) for (const path of changedPaths(root, active.sha, "HEAD")) manualPaths.add(path);
  return { active, manualPaths };
}

export function prepareCandidateBranch(input: BranchInput & {
  readonly updates: readonly ReleaseUpdate[];
  readonly version?: string;
  readonly notesKey?: string | undefined;
}, state = checkoutCandidate(input)): CandidateBranchResult {
  const { root, branch, product, targetRef, targetSha } = input;
  const { active, manualPaths } = state;
  let merged = false;
  const ancestor = runGit(root, ["merge-base", "--is-ancestor", targetSha, "HEAD"], { allowFailure: true });
  if (ancestor.status !== 0) {
    const merge = runGit(root, [...botIdentity, "merge", "--no-ff", "--no-edit", targetSha], { allowFailure: true });
    if (merge.status !== 0) {
      const conflicts = runGit(root, ["diff", "--name-only", "--diff-filter=U"], { allowFailure: true }).stdout.split("\n").filter(Boolean);
      runGit(root, ["merge", "--abort"], { allowFailure: true });
      if (conflicts.length) {
        throw new ReleaseCandidateError("candidate_conflict", `${product}: 候选分支与 ${targetRef} 冲突（${conflicts.join(", ")}），保留人工修订`, {
          branch, conflicts,
        });
      }
      throw new ReleaseCandidateError("candidate_merge_failed", `${product}: 无法合并 ${targetRef}：${merge.stderr.trim() || merge.status}`, {
        branch, stderr: merge.stderr.trim(),
      });
    }
    merged = true;
  }
  const appliedPaths = applyReleaseUpdates(root, input.updates, manualPaths);
  if (appliedPaths.length) runGit(root, ["add", "--", ...appliedPaths]);
  const notesKey = input.updates.length ? input.notesKey : active?.notesKey;
  if (appliedPaths.length || merged || notesKey !== active?.notesKey) {
    runGit(root, [...botIdentity, "commit", "--no-verify", "--allow-empty", "-m", commitMessage(product, input.version, targetSha, manualPaths, notesKey)]);
  }
  const head = currentCommit(root);
  if (hasOriginRemote(root)) {
    const push = runGit(root, ["push", "origin", `HEAD:refs/heads/${branch}`], { allowFailure: true });
    if (push.status !== 0) {
      throw new ReleaseCandidateError("candidate_push_failed", `${product}: 推送候选分支失败；远端可能已更新，请重试`, {
        branch, stderr: push.stderr.trim(),
      });
    }
  }
  const machine = machineRecord(root, "HEAD", product);
  return {
    branch,
    head,
    ...(active?.base ? { previousBase: active.base } : {}),
    manualPaths: [...manualPaths].sort(),
    appliedPaths,
    merged,
    machineCommit: machine?.sha ?? head,
  };
}

function commitMessage(product: string, version: string | undefined, base: string, manualPaths: ReadonlySet<string>, notesKey?: string): string {
  const trailers = [
    `chore(release): prepare ${product}${version ? ` ${version}` : ""}`,
    "",
    `${candidateTrailer}${product}`,
    `${baseTrailer}${base}`,
    ...(notesKey ? [notesTrailer + notesKey] : []),
    `${manualTrailer}${JSON.stringify([...manualPaths].sort())}`,
  ];
  return trailers.join("\n");
}

export function checkoutTarget(root: string, targetRef: string): void {
  runGit(root, ["checkout", targetRef]);
  runGit(root, ["reset", "--hard", targetRef]);
}
