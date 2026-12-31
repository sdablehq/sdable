import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  ReleaseCandidateError,
  candidateBranch,
  isDeferredProduct,
  planReleaseCandidate,
  resolveReleaseBaseline,
  suggestedVersion,
  type CandidateTrigger,
  type ReleaseBaseline,
  type ReleasePleaseCandidate,
} from "./candidate.ts";
import {
  candidateBranchExists,
  checkoutCandidate,
  checkoutTarget,
  commitCount,
  commitSubjects,
  currentCommit,
  fileAtRef,
  prepareCandidateBranch,
  releaseTags,
  runGit,
  rootCommit,
} from "./candidate-git.ts";
import {
  candidateTitle,
  renderCandidateBody,
  type CandidateVerification,
} from "./candidate-body.ts";
import { prepareNotesUpdate, type ReleaseNotesGenerator } from "./release-notes.ts";
import { releaseChangelogErrors, extractChangelogSection } from "./changelog.ts";
import { inspectReleaseFramework, type ReleaseFramework, type ReleaseProduct } from "./framework.ts";
import type { CandidatePullRequests } from "./candidate-github.ts";
import { augmentReleasePleaseUpdates, readReleaseFile, versionFileUpdates, type ReleaseUpdate } from "./updates.ts";

export interface ReleaseCandidateEnvironment {
  readonly root: string;
  readonly trigger: CandidateTrigger;
  readonly products: readonly string[];
  readonly targetRef: string;
  readonly targetBranch: string;
  readonly repository: { readonly owner: string; readonly repo: string };
  readonly pullRequests: CandidatePullRequests;
  readonly buildReleasePleaseCandidate?: (product: ReleaseProduct, baseline: ReleaseBaseline) => Promise<ReleasePleaseCandidate | undefined>;
  readonly generateNotes?: ReleaseNotesGenerator;
  readonly requireChinese?: boolean;
  readonly notesCacheScope?: string;
  readonly log?: (line: string) => void;
  readonly summary?: (markdown: string) => void;
}

export interface ReleaseCandidateOutcome {
  readonly product: string;
  readonly action: string;
  readonly reason: string;
  readonly version?: string;
  readonly branch?: string;
  readonly pullRequestNumber?: number;
  readonly pullRequestUrl?: string;
  readonly warnings: readonly string[];
}

function readManifest(root: string): Record<string, string> {
  const parsed: Record<string, string> = JSON.parse(readFileSync(join(root, ".release-please-manifest.json"), "utf8"));
  return parsed;
}

export interface ReleaseProductVerification extends CandidateVerification {
  readonly version?: string;
  readonly changelogSection?: string;
}

export function verifyReleaseProduct(root: string, productId: string, requireChinese = false): ReleaseProductVerification {
  try {
    const framework: ReleaseFramework = inspectReleaseFramework(root, { native: false });
    const product = framework.products.get(productId);
    if (!product) return { ok: false, failures: [`缺少产品：${productId}`] };
    const changelog = readReleaseFile(root, `${product.root}/CHANGELOG.md`);
    const changelogSection = extractChangelogSection(changelog, product.version);
    const issues = productId === "app" || productId === "connector-catalog"
      ? releaseChangelogErrors(changelog, product.version, requireChinese)
      : changelogSection ? [] : [`缺少 ${product.version} 版本段落`];
    const failures = issues.map(issue => `${product.root}/CHANGELOG.md: ${issue}`);
    return {
      ok: failures.length === 0,
      failures,
      version: product.version,
      ...(changelogSection ? { changelogSection } : {}),
    };
  } catch (error) {
    return { ok: false, failures: [error instanceof Error ? error.message : String(error)] };
  }
}

function currentVersion(root: string, product: ReleaseProduct): string {
  return readReleaseFile(root, `${product.root}/version.txt`).trim();
}

function productVersionAtStart(root: string, sha: string, product: ReleaseProduct): string | undefined {
  const versionFile = fileAtRef(root, sha, `${product.root}/version.txt`)?.trim();
  const packageSource = fileAtRef(root, sha, `${product.root}/package.json`);
  if (!versionFile || !packageSource) return undefined;
  const manifest: { version?: string } = JSON.parse(packageSource);
  return manifest.version === versionFile ? versionFile : undefined;
}

export async function prepareReleaseCandidates(env: ReleaseCandidateEnvironment): Promise<ReleaseCandidateOutcome[]> {
  if (runGit(env.root, ["status", "--porcelain"]).stdout.trim()) {
    throw new ReleaseCandidateError("dirty_worktree", "发布候选需要干净的 checkout");
  }
  const framework = inspectReleaseFramework(env.root, { native: false });
  const targetSha = currentCommit(env.root, env.targetRef);
  const tags = releaseTags(env.root, env.targetRef);
  const rootSha = rootCommit(env.root, env.targetRef);
  const manifest = readManifest(env.root);
  const outcomes: ReleaseCandidateOutcome[] = [];
  try {
    for (const id of env.products) {
      const product = framework.products.get(id);
      if (!product) throw new ReleaseCandidateError("unknown_product", `未知发布产品：${id}`);
      if (isDeferredProduct(id)) {
        outcomes.push({ product: id, action: "deferred", reason: "首版暂缓，不建立候选", warnings: [] });
        continue;
      }
      const sourceStartVersion = productVersionAtStart(env.root, rootSha, product);
      const baseline = resolveReleaseBaseline({
        product,
        tags,
        ...(manifest[product.root] ? { manifestVersion: manifest[product.root] } : {}),
        ...(sourceStartVersion ? { sourceStartVersion } : {}),
        rootCommit: rootSha,
      });
      if (baseline.kind === "missing") {
        const warning = `${id}: ${baseline.label}；请先恢复可定位的发布 tag`;
        env.log?.(warning);
        env.summary?.(`- ${warning}\n`);
        outcomes.push({ product: id, action: "blocked", reason: baseline.label, warnings: [warning] });
        continue;
      }
      const commits = commitCount(env.root, baseline.sha, env.targetRef, baseline.includeStart);
      const pendingCommits = commitSubjects(env.root, baseline.sha, env.targetRef, baseline.includeStart);
      const branch = candidateBranch(id);
      const existing = candidateBranchExists(env.root, branch);
      const releasePlease = env.buildReleasePleaseCandidate ? await env.buildReleasePleaseCandidate(product, baseline) : undefined;
      const plan = planReleaseCandidate({
        trigger: env.trigger,
        product,
        baseline,
        commits,
        existingCandidate: existing,
        ...(releasePlease ? { releasePlease } : {}),
      });
      if (plan.action === "none" || plan.action === "empty") {
        env.log?.(`${id}: ${plan.reason}`);
        env.summary?.(`- ${id}: ${plan.reason}\n`);
        outcomes.push({ product: id, action: plan.action, reason: plan.reason, warnings: [] });
        continue;
      }
      const version = plan.action === "backfill"
        ? suggestedVersion(baseline, framework, product)
        : releasePlease?.version;
      let updates: ReleaseUpdate[];
      if (plan.action === "backfill") {
        if (!version) throw new ReleaseCandidateError("missing_version", `${id}: 补建候选缺少建议版本`);
        updates = versionFileUpdates({ framework, product, version, changelogEntries: pendingCommits });
      } else {
        updates = releasePlease ? augmentReleasePleaseUpdates(product, releasePlease.version, releasePlease.updates) : [];
      }
      const branchInput = { root: env.root, branch, product: id, targetRef: env.targetRef, targetSha };
      const state = checkoutCandidate(branchInput);
      const path = `${product.root}/CHANGELOG.md`;
      const index = updates.findIndex(update => update.path === path);
      let notesKey: string | undefined;
      if (version && index >= 0 && !state.manualPaths.has(path)) {
        const targetContent = fileAtRef(env.root, targetSha, path);
        if (targetContent === undefined) throw new Error(`无法读取 ${path}`);
        const key = state.active?.notesKey;
        const notes = await prepareNotesUpdate({
          product: id, version, targetContent, update: updates[index]!, generate: env.generateNotes,
          cacheScope: env.notesCacheScope, cached: key ? { key, content: readReleaseFile(env.root, path) } : undefined,
        });
        updates[index] = notes;
        notesKey = notes.notesKey;
      }
      const prepared = prepareCandidateBranch({
        ...branchInput, updates, notesKey, ...(version ? { version } : {}),
      }, state);
      const verification = verifyReleaseProduct(env.root, id, env.requireChinese);
      const effectiveVersion = currentVersion(env.root, product);
      const changelog = readReleaseFile(env.root, `${product.root}/CHANGELOG.md`);
      const changelogSection = extractChangelogSection(changelog, effectiveVersion);
      const refreshedCommits = prepared.previousBase
        ? commitSubjects(env.root, prepared.previousBase, env.targetRef)
        : [];
      const body = renderCandidateBody({
        product: id,
        repository: env.repository,
        baseline,
        targetSha,
        targetBranch: env.targetBranch,
        ...(effectiveVersion ? { version: effectiveVersion } : {}),
        action: plan.action,
        reason: plan.reason,
        pendingCommits,
        refreshedCommits,
        ...(changelogSection ? { changelogSection } : {}),
        verification,
        manualPaths: prepared.manualPaths,
      });
      const pullRequest = await env.pullRequests.upsert({
        head: branch,
        base: env.targetBranch,
        title: candidateTitle(id, effectiveVersion),
        body,
      });
      checkoutTarget(env.root, env.targetRef);
      const warningLines = verification.ok ? [] : verification.failures;
      env.log?.(`${id}: ${plan.reason} ${pullRequest.url}`);
      env.summary?.(`- ${id}: ${plan.reason} [PR #${pullRequest.number}](${pullRequest.url})${effectiveVersion ? `，版本 \`${effectiveVersion}\`` : ""}\n`);
      for (const failure of warningLines) env.summary?.(`  - 校验失败：${failure}\n`);
      outcomes.push({
        product: id,
        action: plan.action,
        reason: plan.reason,
        ...(effectiveVersion ? { version: effectiveVersion } : {}),
        branch,
        pullRequestNumber: pullRequest.number,
        pullRequestUrl: pullRequest.url,
        warnings: warningLines,
      });
    }
  } finally {
    try {
      checkoutTarget(env.root, env.targetRef);
    } catch {
      void 0;
    }
  }
  return outcomes;
}
