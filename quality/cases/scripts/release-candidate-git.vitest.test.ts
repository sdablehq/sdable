import assert from "node:assert/strict";
import { test } from "vitest";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import { prepareCandidateBranch, currentCommit, runGit } from "../../../tooling/build/src/release/candidate-git.ts";
import { prependChangelogSection } from "../../../tooling/build/src/release/changelog.ts";
import { ReleaseCandidateError } from "../../../tooling/build/src/release/candidate.ts";
import type { ReleaseUpdate } from "../../../tooling/build/src/release/updates.ts";

const identity = ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid"];

function withoutGitIdentity<T>(run: () => T): T {
  const names = ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM", "GIT_AUTHOR_NAME", "GIT_AUTHOR_EMAIL", "GIT_COMMITTER_NAME", "GIT_COMMITTER_EMAIL"];
  const saved = new Map(names.map(name => [name, process.env[name]]));
  process.env.GIT_CONFIG_GLOBAL = "/dev/null";
  process.env.GIT_CONFIG_SYSTEM = "/dev/null";
  for (const name of names.slice(2)) delete process.env[name];
  try {
    return run();
  } finally {
    for (const [name, value] of saved) {
      if (value === undefined) delete process.env[name];
      else process.env[name] = value;
    }
  }
}

function git(root: string, args: readonly string[]): string {
  const result = spawnSync("git", [...identity, ...args], { cwd: root, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}

function commit(root: string, message: string): string {
  git(root, ["add", "-A"]);
  git(root, ["commit", "--no-verify", "-m", message]);
  return git(root, ["rev-parse", "HEAD"]);
}

function updates(version: string): ReleaseUpdate[] {
  return [
    { path: "version.txt", updater: { updateContent: () => `${version}\n` } },
    { path: "CHANGELOG.md", updater: { updateContent: content => prependChangelogSection(content, version, [`- ${version}`]) } },
  ];
}

function fixtureRepository(): { root: string; targetSha: string } {
  const base = mkdtempSync(join(tmpdir(), "sdable-release-candidate-"));
  const origin = join(base, "origin.git");
  const work = join(base, "work");
  git(base, ["init", "--bare", "--initial-branch=main", origin]);
  git(base, ["clone", origin, work]);
  git(work, ["checkout", "-b", "main"]);
  writeFileSync(join(work, "version.txt"), "0.1.0\n");
  writeFileSync(join(work, "CHANGELOG.md"), "# App changelog\n");
  commit(work, "chore: initial public source");
  git(work, ["tag", "v0.1.0"]);
  writeFileSync(join(work, "shared.txt"), "shared\n");
  const targetSha = commit(work, "fix(shared): release tooling");
  git(work, ["push", "origin", "main", "--tags"]);
  return { root: work, targetSha };
}

test("candidate branch creates one version commit and re-running the same request is idempotent", () => {
  const { root, targetSha } = fixtureRepository();
  try {
    const first = withoutGitIdentity(() => prepareCandidateBranch({
      root, branch: "release-candidate--app", product: "app", targetRef: "main", targetSha, updates: updates("0.1.1"), version: "0.1.1",
    }));
    assert.equal([...first.appliedPaths].sort().join(","), "CHANGELOG.md,version.txt");
    assert.equal(readFileSync(join(root, "version.txt"), "utf8"), "0.1.1\n");
    assert.match(readFileSync(join(root, "CHANGELOG.md"), "utf8"), /## 0\.1\.1/);
    assert.equal(git(root, ["ls-remote", "--heads", "origin", "refs/heads/release-candidate--app"]).length > 0, true);

    const second = withoutGitIdentity(() => prepareCandidateBranch({
      root, branch: "release-candidate--app", product: "app", targetRef: "main", targetSha, updates: updates("0.1.1"), version: "0.1.1",
    }));
    assert.equal(second.head, first.head);
    assert.deepEqual(second.appliedPaths, []);
    assert.equal(git(root, ["rev-list", "--count", "origin/main..origin/release-candidate--app"]), "1");
  } finally {
    rmSync(root, { recursive: true, force: true });
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
});

test("manual revisions survive later automatic refreshes and new main commits", () => {
  const { root, targetSha } = fixtureRepository();
  try {
    withoutGitIdentity(() => prepareCandidateBranch({
      root, branch: "release-candidate--app", product: "app", targetRef: "main", targetSha, updates: updates("0.1.1"), version: "0.1.1",
    }));
    writeFileSync(join(root, "CHANGELOG.md"), `${readFileSync(join(root, "CHANGELOG.md"), "utf8")}\n人工修订说明\n`);
    git(root, ["add", "-A"]);
    git(root, ["commit", "--no-verify", "-m", "docs(release): finalize notes"]);
    const manualHead = git(root, ["rev-parse", "HEAD"]);
    git(root, ["push", "origin", "HEAD:refs/heads/release-candidate--app"]);

    git(root, ["checkout", "main"]);
    writeFileSync(join(root, "main.txt"), "next\n");
    const nextTarget = commit(root, "feat(shared): advance main");
    git(root, ["push", "origin", "main"]);

    const refreshed = withoutGitIdentity(() => prepareCandidateBranch({
      root, branch: "release-candidate--app", product: "app", targetRef: "main", targetSha: nextTarget, updates: updates("0.1.2"), version: "0.1.2",
    }));
    assert.equal(refreshed.merged, true);
    assert.ok(refreshed.manualPaths.includes("CHANGELOG.md"));
    assert.deepEqual(refreshed.appliedPaths, ["version.txt"]);
    assert.equal(git(root, ["merge-base", "--is-ancestor", manualHead, "HEAD"]), "");
    assert.equal(readFileSync(join(root, "version.txt"), "utf8"), "0.1.2\n");
    assert.match(readFileSync(join(root, "CHANGELOG.md"), "utf8"), /人工修订说明/);
    assert.doesNotMatch(readFileSync(join(root, "CHANGELOG.md"), "utf8"), /## 0\.1\.2/);
    assert.equal(readFileSync(join(root, "main.txt"), "utf8"), "next\n");
    assert.equal(currentCommit(root), refreshed.head);

    git(root, ["checkout", "main"]);
    writeFileSync(join(root, "main2.txt"), "again\n");
    const laterTarget = commit(root, "fix(shared): advance main again");
    git(root, ["push", "origin", "main"]);
    const secondRefresh = withoutGitIdentity(() => prepareCandidateBranch({
      root, branch: "release-candidate--app", product: "app", targetRef: "main", targetSha: laterTarget, updates: updates("0.1.3"), version: "0.1.3",
    }));
    assert.ok(secondRefresh.manualPaths.includes("CHANGELOG.md"));
    assert.deepEqual(secondRefresh.appliedPaths, ["version.txt"]);
    assert.match(readFileSync(join(root, "CHANGELOG.md"), "utf8"), /人工修订说明/);
    assert.doesNotMatch(readFileSync(join(root, "CHANGELOG.md"), "utf8"), /## 0\.1\.3/);
    assert.equal(readFileSync(join(root, "version.txt"), "utf8"), "0.1.3\n");
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
});

test("a recreated candidate does not inherit manual paths from merged history", () => {
  const { root, targetSha } = fixtureRepository();
  try {
    withoutGitIdentity(() => prepareCandidateBranch({
      root, branch: "release-candidate--app", product: "app", targetRef: "main", targetSha, updates: updates("0.1.1"), version: "0.1.1",
    }));
    writeFileSync(join(root, "CHANGELOG.md"), `${readFileSync(join(root, "CHANGELOG.md"), "utf8")}\n人工修订说明\n`);
    git(root, ["add", "-A"]);
    git(root, ["commit", "--no-verify", "-m", "docs(release): finalize notes"]);
    git(root, ["push", "origin", "HEAD:refs/heads/release-candidate--app"]);

    git(root, ["checkout", "main"]);
    git(root, ["merge", "--no-ff", "--no-edit", "release-candidate--app"]);
    git(root, ["push", "origin", "main"]);
    git(root, ["push", "origin", "--delete", "release-candidate--app"]);
    git(root, ["branch", "-D", "release-candidate--app"]);
    writeFileSync(join(root, "main-next.txt"), "next\n");
    const nextTarget = commit(root, "fix(shared): advance merged main");
    git(root, ["push", "origin", "main"]);

    const rebuilt = withoutGitIdentity(() => prepareCandidateBranch({
      root, branch: "release-candidate--app", product: "app", targetRef: "main", targetSha: nextTarget, updates: updates("0.2.0"), version: "0.2.0",
    }));
    assert.deepEqual(rebuilt.manualPaths, []);
    assert.deepEqual([...rebuilt.appliedPaths].sort(), ["CHANGELOG.md", "version.txt"]);
    assert.match(readFileSync(join(root, "CHANGELOG.md"), "utf8"), /## 0\.2\.0/);
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
});

test("a conflicting main revision is reported instead of overwriting the candidate", () => {
  const { root, targetSha } = fixtureRepository();
  try {
    withoutGitIdentity(() => prepareCandidateBranch({
      root, branch: "release-candidate--app", product: "app", targetRef: "main", targetSha, updates: updates("0.1.1"), version: "0.1.1",
    }));
    writeFileSync(join(root, "version.txt"), "0.1.1-manual\n");
    git(root, ["add", "-A"]);
    git(root, ["commit", "--no-verify", "-m", "chore: manual version"]);
    const before = git(root, ["rev-parse", "HEAD"]);
    git(root, ["push", "origin", "HEAD:refs/heads/release-candidate--app"]);

    git(root, ["checkout", "main"]);
    writeFileSync(join(root, "version.txt"), "0.1.0-main\n");
    const nextTarget = commit(root, "fix(shared): move main version");
    git(root, ["push", "origin", "main"]);

    assert.throws(
      () => withoutGitIdentity(() => prepareCandidateBranch({
        root, branch: "release-candidate--app", product: "app", targetRef: "main", targetSha: nextTarget, updates: updates("0.1.2"), version: "0.1.2",
      })),
      (error: unknown) => error instanceof ReleaseCandidateError && error.code === "candidate_conflict",
    );
    assert.equal(git(root, ["merge-base", "--is-ancestor", before, "HEAD"]), "");
    assert.match(runGit(root, ["status", "--porcelain"]).stdout, /^$/);
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
});
