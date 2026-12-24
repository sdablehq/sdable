import assert from "node:assert/strict";
import { test } from "vitest";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { spawnSync } from "node:child_process";
import { prepareReleaseCandidates, verifyReleaseProduct } from "../../../tooling/build/src/release/candidate-cli.ts";
import type { CandidatePullRequest, CandidatePullRequests } from "../../../tooling/build/src/release/candidate-github.ts";
import { inspectReleaseFramework } from "../../../tooling/build/src/release/framework.ts";
import { versionFileUpdates } from "../../../tooling/build/src/release/updates.ts";
import { prependChangelogSection } from "../../../tooling/build/src/release/changelog.ts";

const identity = ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid"];

function withoutGitIdentity<T>(run: () => Promise<T>): Promise<T> {
  const names = ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM", "GIT_AUTHOR_NAME", "GIT_AUTHOR_EMAIL", "GIT_COMMITTER_NAME", "GIT_COMMITTER_EMAIL"];
  const saved = new Map(names.map(name => [name, process.env[name]]));
  process.env.GIT_CONFIG_GLOBAL = "/dev/null";
  process.env.GIT_CONFIG_SYSTEM = "/dev/null";
  for (const name of names.slice(2)) delete process.env[name];
  return run().finally(() => {
    for (const [name, value] of saved) {
      if (value === undefined) delete process.env[name];
      else process.env[name] = value;
    }
  });
}

function git(root: string, args: readonly string[]): string {
  const result = spawnSync("git", [...identity, ...args], { cwd: root, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}

function write(root: string, path: string, content: string): void {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), content);
}

function commit(root: string, message: string): string {
  git(root, ["add", "-A"]);
  git(root, ["commit", "--no-verify", "-m", message]);
  return git(root, ["rev-parse", "HEAD"]);
}

function productFiles(root: string, id: string, path: string, version: string, app = false): void {
  write(root, `${path}/version.txt`, `${version}\n`);
  write(root, `${path}/CHANGELOG.md`, `# ${id} changelog\n\n## ${version}\n\n### English\n\n- fixture\n\n### 简体中文\n\n- 示例变更\n`);
  write(root, `${path}/package.json`, JSON.stringify({ name: `@sdable/${id}`, version, sdableDelivery: { id } }, null, 2) + "\n");
  if (app) {
    write(root, `${path}/host/tauri.conf.json`, JSON.stringify({ version }, null, 2) + "\n");
    write(root, `${path}/host/Cargo.toml`, `[package]\nname = "sdable-desktop"\nversion = "${version}"\n`);
  }
}

function fixtureRepository(options: { readonly commitAfterTag?: boolean } = {}): string {
  const base = mkdtempSync(join(tmpdir(), "sdable-release-cli-"));
  const origin = join(base, "origin.git");
  const work = join(base, "work");
  git(base, ["init", "--bare", "--initial-branch=main", origin]);
  git(base, ["clone", origin, work]);
  git(work, ["checkout", "-b", "main"]);
  write(work, "package.json", JSON.stringify({ name: "fixture", private: true }, null, 2) + "\n");
  write(work, "pnpm-workspace.yaml", "packages:\n  - \"apps/desktop\"\n  - \"previews/web\"\n  - \"previews/tauri\"\n  - \"connectors/catalog\"\n");
  write(work, "Cargo.lock", '[[package]]\nname = "sdable-desktop"\nversion = "0.1.0"\n');
  write(work, "release-please-config.json", JSON.stringify({
    "separate-pull-requests": true,
    packages: {
      "apps/desktop": { component: "app", "release-type": "simple", "include-component-in-tag": false, "initial-version": "0.1.0", "version-file": "version.txt",
        "extra-files": [
          { type: "json", path: "/apps/desktop/package.json", jsonpath: "$.version" },
          { type: "json", path: "/apps/desktop/host/tauri.conf.json", jsonpath: "$.version" },
          { type: "toml", path: "/apps/desktop/host/Cargo.toml", jsonpath: "$.package.version" },
        ] },
      "previews/web": { component: "preview-web", "release-type": "simple", "initial-version": "0.1.0", "version-file": "version.txt",
        "extra-files": [{ type: "json", path: "/previews/web/package.json", jsonpath: "$.version" }] },
      "previews/tauri": { component: "preview-tauri", "release-type": "simple", "initial-version": "0.1.0", "version-file": "version.txt",
        "extra-files": [{ type: "json", path: "/previews/tauri/package.json", jsonpath: "$.version" }] },
      "connectors/catalog": { component: "connector-catalog", "release-type": "simple", "initial-version": "0.1.0", "version-file": "version.txt",
        "extra-files": [{ type: "json", path: "/connectors/catalog/package.json", jsonpath: "$.version" }] },
    },
  }, null, 2) + "\n");
  write(work, ".release-please-manifest.json", JSON.stringify({ "previews/web": "0.1.0", "previews/tauri": "0.1.0", "connectors/catalog": "0.1.2" }, null, 2) + "\n");
  productFiles(work, "app", "apps/desktop", "0.1.0", true);
  productFiles(work, "preview-web", "previews/web", "0.1.0");
  productFiles(work, "preview-tauri", "previews/tauri", "0.1.0");
  productFiles(work, "connector-catalog", "connectors/catalog", "0.1.2");
  commit(work, "chore: initial public source");
  git(work, ["tag", "v0.1.0"]);
  if (options.commitAfterTag !== false) {
    write(work, "shared.txt", "shared\n");
    commit(work, "fix(shared): release tooling");
  }
  git(work, ["push", "origin", "main", "--tags"]);
  return realpathSync(work);
}

function pullRequests(): CandidatePullRequests & { readonly all: Map<string, CandidatePullRequest>; readonly bodies: Map<number, string>; readonly titles: Map<number, string> } {
  const all = new Map<string, CandidatePullRequest>();
  const bodies = new Map<number, string>();
  const titles = new Map<number, string>();
  return {
    all,
    bodies,
    titles,
    async find(head) { return all.get(head); },
    async upsert(input) {
      const existing = all.get(input.head);
      if (existing) {
        bodies.set(existing.number, input.body);
        titles.set(existing.number, input.title);
        return existing;
      }
      const created = { number: all.size + 1, url: `https://github.com/sdablehq/sdable/pull/${all.size + 1}`, head: input.head };
      all.set(input.head, created);
      bodies.set(created.number, input.body);
      titles.set(created.number, input.title);
      return created;
    },
  };
}

function candidateUpdates(root: string, version: string): ReturnType<typeof versionFileUpdates> {
  const framework = inspectReleaseFramework(root);
  const product = framework.products.get("app");
  assert.ok(product);
  return versionFileUpdates({ framework, product, version, changelogEntries: ["feat(app): add candidate flow"] });
}

test("automatic and repeated requests return one candidate with version files and changelog", async () => {
  const root = fixtureRepository();
  try {
    const prs = pullRequests();
    const build = async () => ({ version: "0.1.1", updates: candidateUpdates(root, "0.1.1") });
    const environment = {
      root, trigger: "push" as const, products: ["app"], targetRef: "main", targetBranch: "main",
      repository: { owner: "sdablehq", repo: "sdable" }, pullRequests: prs, buildReleasePleaseCandidate: build,
    };
    const first = await prepareReleaseCandidates(environment);
    assert.equal(first[0]?.action, "create");
    assert.equal(prs.all.size, 1);
    assert.equal(git(root, ["show", "release-candidate--app:apps/desktop/version.txt"]), "0.1.1");
    assert.match(git(root, ["show", "release-candidate--app:apps/desktop/CHANGELOG.md"]), /## 0\.1\.1/);

    const second = await prepareReleaseCandidates({ ...environment, trigger: "manual" });
    assert.equal(second[0]?.action, "refresh");
    assert.equal(prs.all.size, 1);
    assert.equal(second[0]?.pullRequestNumber, first[0]?.pullRequestNumber);
    assert.equal(git(root, ["rev-list", "--count", "main..release-candidate--app"]), "1");

    write(root, "shared.txt", "next\n");
    commit(root, "fix(shared): advance main");
    git(root, ["push", "origin", "main"]);
    const buildNext = async () => ({ version: "0.1.2", updates: candidateUpdates(root, "0.1.2") });
    const third = await withoutGitIdentity(() => prepareReleaseCandidates({ ...environment, buildReleasePleaseCandidate: buildNext }));
    assert.equal(third[0]?.action, "refresh");
    assert.equal(prs.all.size, 1);
    assert.equal(third[0]?.pullRequestNumber, first[0]?.pullRequestNumber);
    assert.equal(git(root, ["show", "release-candidate--app:apps/desktop/version.txt"]), "0.1.2");
    assert.equal(git(root, ["show", "release-candidate--app:shared.txt"]), "next");

    write(root, "shared2.txt", "again\n");
    commit(root, "fix(shared): advance again");
    git(root, ["push", "origin", "main"]);
    const fourth = await withoutGitIdentity(() => prepareReleaseCandidates({
      root, trigger: "push", products: ["app"], targetRef: "main", targetBranch: "main",
      repository: { owner: "sdablehq", repo: "sdable" }, pullRequests: prs,
    }));
    assert.equal(fourth[0]?.action, "refresh");
    assert.equal(prs.all.size, 1);
    assert.equal(fourth[0]?.pullRequestNumber, first[0]?.pullRequestNumber);
    assert.equal(git(root, ["show", "release-candidate--app:apps/desktop/version.txt"]), "0.1.2");
    assert.equal(git(root, ["show", "release-candidate--app:shared2.txt"]), "again");
    assert.match(prs.bodies.get(first[0]?.pullRequestNumber ?? 0) ?? "", /fix\(shared\): advance again/);
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
}, 60_000);

test("an injected generator is used in preparation and the PR previews the same reviewed translations", async () => {
  const root = fixtureRepository();
  try {
    const prs = pullRequests();
    const [outcome] = await prepareReleaseCandidates({
      root, trigger: "push", products: ["app"], targetRef: "main", targetBranch: "main",
      repository: { owner: "sdablehq", repo: "sdable" }, pullRequests: prs,
      buildReleasePleaseCandidate: async () => ({ version: "0.1.1", updates: candidateUpdates(root, "0.1.1") }),
      generateNotes: async ({ product, version, sources }) => {
        assert.equal(product, "app");
        assert.equal(version, "0.1.1");
        return { changes: sources.map(({ category, id }) => ({
          category, sources: [id], en: "Prepare release drafts.", zh: "准备发布草稿。",
        })) };
      },
    });
    assert.deepEqual(outcome?.warnings, []);
    const body = prs.bodies.get(outcome!.pullRequestNumber!)!;
    assert.match(body, /### ✨ New Features\n\n- Prepare release drafts\./);
    assert.match(body, /### ✨ 新功能\n\n- 准备发布草稿。/);
    assert.ok(body.indexOf("准备发布草稿。") < body.indexOf("## 发布候选"));
    const changelog = git(root, ["show", "release-candidate--app:apps/desktop/CHANGELOG.md"]);
    assert.match(changelog, /### 简体中文\n\n#### 新功能\n\n- 准备发布草稿。/);
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
}, 30_000);

test("bilingual retries reuse validated notes, protect edits and keep the remote unchanged on failure", async () => {
  const root = fixtureRepository();
  try {
    const prs = pullRequests();
    let calls = 0;
    const prepare = (scope: string, fail = false) => prepareReleaseCandidates({
      root, trigger: "push", products: ["app"], targetRef: "main", targetBranch: "main",
      repository: { owner: "sdablehq", repo: "sdable" }, pullRequests: prs,
      buildReleasePleaseCandidate: async () => ({ version: "0.1.1", updates: candidateUpdates(root, "0.1.1") }),
      requireChinese: true, notesCacheScope: scope,
      generateNotes: async ({ sources }) => {
        calls++;
        if (fail) throw new Error("service unavailable");
        return { changes: sources.map(({ id, category }) => ({ sources: [id], category, en: "Draft", zh: "草稿" })) };
      },
    });
    await prepare("one");
    const original = git(root, ["rev-parse", "origin/release-candidate--app"]);
    await prepare("one");
    assert.equal(calls, 1);
    assert.equal(git(root, ["rev-parse", "origin/release-candidate--app"]), original);
    await assert.rejects(prepare("two", true), /service unavailable/);
    assert.equal(git(root, ["rev-parse", "origin/release-candidate--app"]), original);
    assert.equal(git(root, ["branch", "--show-current"]), "main");
    await prepare("two");
    assert.equal(calls, 3);
    git(root, ["checkout", "release-candidate--app"]);
    const file = "apps/desktop/CHANGELOG.md";
    const notes = readFileSync(join(root, file), "utf8");
    write(root, file, notes.replace("草稿", "人工定稿"));
    commit(root, "docs: review Chinese wording");
    git(root, ["push", "origin", "release-candidate--app"]);
    git(root, ["checkout", "main"]);
    await prepare("three", true);
    assert.equal(calls, 3);
    assert.match(git(root, ["show", "origin/release-candidate--app:" + file]), /人工定稿/);
    write(root, file, "# App changelog\n\n## 0.1.0\n\n### English\n\n- English only.\n");
    assert.equal(verifyReleaseProduct(root, "app").ok, true);
    assert.equal(verifyReleaseProduct(root, "app", true).ok, false);
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
}, 60_000);

test("manual preparation backfills a shared-only candidate and reports an empty range", async () => {
  const root = fixtureRepository();
  try {
    const prs = pullRequests();
    const outcomes = await prepareReleaseCandidates({
      root, trigger: "manual", products: ["app"], targetRef: "main", targetBranch: "main",
      repository: { owner: "sdablehq", repo: "sdable" }, pullRequests: prs,
    });
    assert.equal(outcomes[0]?.action, "backfill");
    assert.equal(outcomes[0]?.version, "0.1.1");
    assert.equal(prs.all.size, 1);
    assert.match(git(root, ["show", "release-candidate--app:apps/desktop/version.txt"]), /0\.1\.1/);

    const emptyRoot = fixtureRepository({ commitAfterTag: false });
    try {
      const emptyPrs = pullRequests();
      const empty = await prepareReleaseCandidates({
        root: emptyRoot, trigger: "manual", products: ["app"], targetRef: "main", targetBranch: "main",
        repository: { owner: "sdablehq", repo: "sdable" }, pullRequests: emptyPrs,
      });
      assert.equal(empty[0]?.action, "empty");
      assert.equal(empty[0]?.reason, "没有新增提交");
      assert.equal(emptyPrs.all.size, 0);
    } finally {
      rmSync(join(emptyRoot, ".."), { recursive: true, force: true });
    }
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
}, 30_000);

test("deferred previews never receive a candidate", async () => {
  const root = fixtureRepository();
  try {
    const prs = pullRequests();
    const outcomes = await prepareReleaseCandidates({
      root, trigger: "manual", products: ["preview-web"], targetRef: "main", targetBranch: "main",
      repository: { owner: "sdablehq", repo: "sdable" }, pullRequests: prs,
    });
    assert.deepEqual(outcomes.map(item => item.action), ["deferred"]);
    assert.equal(prs.all.size, 0);
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
});

test("merge verification names the inconsistent version or changelog file", () => {
  const root = fixtureRepository({ commitAfterTag: false });
  try {
    const healthy = verifyReleaseProduct(root, "app");
    assert.equal(healthy.ok, true);
    assert.deepEqual(healthy.failures, []);
    assert.equal(healthy.version, "0.1.0");
    assert.match(healthy.changelogSection ?? "", /## 0\.1\.0/);
    write(root, "apps/desktop/version.txt", "9.9.9\n");
    const versionFailure = verifyReleaseProduct(root, "app");
    assert.equal(versionFailure.ok, false);
    assert.match(versionFailure.failures.join("\n"), /apps\/desktop\/version\.txt/);
    write(root, "apps/desktop/version.txt", "0.1.0\n");
    write(root, "apps/desktop/CHANGELOG.md", "# App changelog\n");
    const changelogFailure = verifyReleaseProduct(root, "app");
    assert.equal(changelogFailure.ok, false);
    assert.match(changelogFailure.failures.join("\n"), /apps\/desktop\/CHANGELOG\.md/);
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
}, 30_000);

test("manual version edits remain the candidate version authority", async () => {
  const root = fixtureRepository();
  try {
    const prs = pullRequests();
    const repository = { owner: "sdablehq", repo: "sdable" };
    const first = await prepareReleaseCandidates({
      root, trigger: "push", products: ["app"], targetRef: "main", targetBranch: "main", repository, pullRequests: prs,
      buildReleasePleaseCandidate: async () => ({ version: "0.1.1", updates: candidateUpdates(root, "0.1.1") }),
    });
    assert.equal(first[0]?.version, "0.1.1");

    git(root, ["checkout", "release-candidate--app"]);
    write(root, "apps/desktop/version.txt", "0.2.0\n");
    const packageJson: { version: string } = JSON.parse(readFileSync(join(root, "apps/desktop/package.json"), "utf8"));
    packageJson.version = "0.2.0";
    write(root, "apps/desktop/package.json", JSON.stringify(packageJson, null, 2) + "\n");
    const tauri: { version: string } = JSON.parse(readFileSync(join(root, "apps/desktop/host/tauri.conf.json"), "utf8"));
    tauri.version = "0.2.0";
    write(root, "apps/desktop/host/tauri.conf.json", JSON.stringify(tauri, null, 2) + "\n");
    write(root, "apps/desktop/host/Cargo.toml", readFileSync(join(root, "apps/desktop/host/Cargo.toml"), "utf8").replace(/^version = "0\.1\.1"$/m, "version = \"0.2.0\""));
    write(root, "Cargo.lock", readFileSync(join(root, "Cargo.lock"), "utf8").replace(/(name = "sdable-desktop"\nversion = ")[^"]*(")/, "$1" + "0.2.0$2"));
    const manifest: Record<string, string> = JSON.parse(readFileSync(join(root, ".release-please-manifest.json"), "utf8"));
    manifest["apps/desktop"] = "0.2.0";
    write(root, ".release-please-manifest.json", JSON.stringify(manifest, null, 2) + "\n");
    write(root, "apps/desktop/CHANGELOG.md", prependChangelogSection(readFileSync(join(root, "apps/desktop/CHANGELOG.md"), "utf8"), "0.2.0", ["- 人工定稿"]));
    commit(root, "chore(release): finalize app 0.2.0");
    git(root, ["push", "origin", "HEAD:refs/heads/release-candidate--app"]);

    git(root, ["checkout", "main"]);
    write(root, "shared.txt", "next\n");
    commit(root, "feat(app): advance main after finalization");
    git(root, ["push", "origin", "main"]);

    const refreshed = await withoutGitIdentity(() => prepareReleaseCandidates({
      root, trigger: "push", products: ["app"], targetRef: "main", targetBranch: "main", repository, pullRequests: prs,
      buildReleasePleaseCandidate: async () => ({ version: "0.1.1", updates: candidateUpdates(root, "0.1.1") }),
    }));
    assert.equal(refreshed[0]?.version, "0.2.0");
    assert.equal(git(root, ["show", "release-candidate--app:apps/desktop/version.txt"]), "0.2.0");
    assert.match(prs.titles.get(first[0]?.pullRequestNumber ?? 0) ?? "", /0\.2\.0/);
    const body = prs.bodies.get(first[0]?.pullRequestNumber ?? 0) ?? "";
    assert.match(body, /候选版本：`0\.2\.0`/);
    assert.doesNotMatch(body, /候选版本：`0\.1\.1`/);
    assert.match(body, /## 交付说明 · 0\.2\.0/);
    assert.match(body, /人工定稿/);
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
}, 30_000);

test("connector-catalog uses its launch version at the audited source start as the baseline", async () => {
  const root = fixtureRepository();
  try {
    const prs = pullRequests();
    const outcomes = await prepareReleaseCandidates({
      root, trigger: "manual", products: ["connector-catalog"], targetRef: "main", targetBranch: "main",
      repository: { owner: "sdablehq", repo: "sdable" }, pullRequests: prs,
    });
    assert.equal(outcomes[0]?.action, "backfill");
    assert.equal(outcomes[0]?.version, "0.1.3");
    assert.equal(prs.all.size, 1);
    assert.equal(git(root, ["show", "release-candidate--connector-catalog:connectors/catalog/version.txt"]), "0.1.3");
    const body = prs.bodies.get(outcomes[0]?.pullRequestNumber ?? 0) ?? "";
    assert.match(body, /公开源码起始提交/);
    assert.match(body, /connector-catalog 0\.1\.2/);
    assert.match(body, /候选版本：`0\.1\.3`/);
  } finally {
    rmSync(join(root, ".."), { recursive: true, force: true });
  }
}, 30_000);
