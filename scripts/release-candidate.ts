import { appendFileSync } from "node:fs";
import { repositoryRoot } from "../tooling/build/src/release/framework.ts";
import { openProductIds, ReleaseCandidateError, type CandidateTrigger } from "../tooling/build/src/release/candidate.ts";
import {
  prepareReleaseCandidates,
  verifyReleaseProduct,
  type ReleaseCandidateOutcome,
} from "../tooling/build/src/release/candidate-cli.ts";
import { githubPullRequests } from "../tooling/build/src/release/candidate-github.ts";
import { createLlmNotesGenerator, useLlmNotes } from "../tooling/build/src/release/llm-release-notes.ts";
import { runGit } from "../tooling/build/src/release/candidate-git.ts";

function usage(): string {
  return "Usage: release-candidate.ts prepare | verify --product <id>";
}

function required(name: string): string {
  const value = process.env[name]?.trim();
  if (!value) throw new ReleaseCandidateError("missing_environment", `缺少环境变量：${name}`);
  return value;
}

function repository(): { owner: string; repo: string } {
  const [owner, repo, ...rest] = required("GITHUB_REPOSITORY").split("/");
  if (!owner || !repo || rest.length) throw new ReleaseCandidateError("invalid_repository", "GITHUB_REPOSITORY 必须为 OWNER/REPO");
  return { owner, repo };
}

function trigger(): CandidateTrigger {
  if (process.env.GITHUB_EVENT_NAME === "workflow_dispatch") return "manual";
  if (process.env.GITHUB_EVENT_NAME === "push") return "push";
  return process.env.SDABLE_RELEASE_TRIGGER === "manual" ? "manual" : "push";
}

function writeSummary(markdown: string): void {
  const file = process.env.GITHUB_STEP_SUMMARY;
  if (file) appendFileSync(file, markdown);
}

function reportOutcomes(outcomes: readonly ReleaseCandidateOutcome[]): boolean {
  for (const outcome of outcomes) {
    console.log(`${outcome.product}: ${outcome.action} — ${outcome.reason}`);
    for (const warning of outcome.warnings) console.warn(`warning: ${warning}`);
  }
  return outcomes.some(outcome => outcome.warnings.length > 0);
}

async function prepare(): Promise<number> {
  const llm = useLlmNotes(process.env.RELEASE_NOTES_MODE);
  const notes = llm ? createLlmNotesGenerator({
    baseUrl: required("RELEASE_NOTES_BASE_URL"),
    model: required("RELEASE_NOTES_MODEL"),
    apiKey: required("RELEASE_NOTES_API_KEY"),
  }) : {};
  // Child processes for Git, pnpm and verification must not inherit the service key.
  delete process.env.RELEASE_NOTES_API_KEY;
  const manual = trigger() === "manual";
  const repositoryValue = repository();
  const token = process.env.RELEASE_PLEASE_TOKEN?.trim();
  if (!token) throw new ReleaseCandidateError("missing_token", "需要 RELEASE_PLEASE_TOKEN；使用 GITHUB_TOKEN 创建的候选 PR 不会触发合并检查");
  const products = manual ? [required("SDABLE_RELEASE_PRODUCT")] : openProductIds();
  if (products.some(product => !openProductIds().includes(product))) {
    throw new ReleaseCandidateError("deferred_product", `首版暂缓或未知产品：${products.join(", ")}`);
  }
  const targetBranch = process.env.SDABLE_RELEASE_TARGET_BRANCH ?? "main";
  const targetRef = `origin/${targetBranch}`;
  runGit(repositoryRoot, ["fetch", "origin", targetBranch]);
  const { buildReleasePleaseCandidate, createReleasePleaseGithub } = await import("../tooling/build/src/release/release-please.ts");
  const github = await createReleasePleaseGithub({ ...repositoryValue, defaultBranch: targetBranch, token });
  const outcomes = await prepareReleaseCandidates({
    root: repositoryRoot,
    ...notes,
    trigger: manual ? "manual" : "push",
    products,
    targetRef,
    targetBranch,
    repository: repositoryValue,
    pullRequests: githubPullRequests({ ...repositoryValue, token }),
    buildReleasePleaseCandidate: (product, baseline) => buildReleasePleaseCandidate(product, github, targetBranch, baseline.rpBase),
    log: line => console.log(line),
    summary: writeSummary,
  });
  const problems = reportOutcomes(outcomes);
  return (manual || llm) && problems ? 1 : 0;
}

function verify(product: string): number {
  const requireChinese = useLlmNotes(process.env.RELEASE_NOTES_MODE);
  const base = process.env.SDABLE_RELEASE_BASE_SHA;
  if (requireChinese && base && (!/^[a-f0-9]{40}$/.test(base) ||
      runGit(repositoryRoot, ["merge-base", "--is-ancestor", base, "HEAD"], { allowFailure: true }).status !== 0)) {
    throw new Error("候选未包含目标分支的最新提交，请重新准备发布");
  }
  const result = verifyReleaseProduct(repositoryRoot, product, requireChinese);
  console.log(JSON.stringify(result));
  if (!result.ok) for (const failure of result.failures) console.error(failure);
  return result.ok ? 0 : 1;
}

const [command = "prepare", flag, value] = process.argv.slice(2);
try {
  if (command === "prepare") {
    process.exitCode = await prepare();
  } else if (command === "verify") {
    if (flag !== "--product" || !value || process.argv.slice(2).length !== 3) throw new Error(usage());
    process.exitCode = verify(value);
  } else {
    throw new Error(usage());
  }
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  if (error instanceof ReleaseCandidateError) console.error(JSON.stringify({ code: error.code, data: error.data }));
  process.exitCode = 1;
}
