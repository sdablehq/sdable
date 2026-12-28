import assert from "node:assert/strict";
import { test } from "vitest";
import { prepareNotesUpdate } from "../../../tooling/build/src/release/release-notes.ts";
import { releaseChangelogErrors } from "../../../tooling/build/src/release/changelog.ts";
import { writeFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { buildReleasePleaseCandidate, type ReleasePleaseScm } from "../../../tooling/build/src/release/release-please.ts";
import type { ReleaseProduct } from "../../../tooling/build/src/release/framework.ts";
import { applyReleaseUpdates, augmentReleasePleaseUpdates } from "../../../tooling/build/src/release/updates.ts";

const sourceRoot = fileURLToPath(new URL("../../../", import.meta.url));
const baselineSha = "b".repeat(40);

// Keep the simulated release and its manifest independent of the checkout's own version.
function fixtureFile(path: string, version = "0.1.0"): string {
  const content = readFileSync(join(sourceRoot, path), "utf8");
  if (path === ".release-please-manifest.json") {
    return JSON.stringify({ ...JSON.parse(content), "apps/desktop": version, "connectors/catalog": "0.1.2" });
  }
  if (path === "apps/desktop/CHANGELOG.md") return `# Changes\n\n## ${version}\n\nBaseline\n`;
  if (path === "apps/desktop/version.txt") return version + "\n";
  if (path === "Cargo.lock") return content.replace(/(name = "sdable-desktop"\nversion = ")[^"]+/, `$1${version}`);
  if (path === "apps/desktop/host/Cargo.toml") return content.replace(/^version = "[^"]+"/m, `version = "${version}"`);
  if (path === "apps/desktop/package.json" || path === "apps/desktop/host/tauri.conf.json") {
    return JSON.stringify({ ...JSON.parse(content), version });
  }
  return content;
}

function mockScm(
  commits: { sha: string; message: string; files: string[] }[],
  releases: { tagName: string; name: string; sha: string; notes: string }[] = [{ tagName: "v0.1.0", name: "v0.1.0", sha: baselineSha, notes: "" }],
  tags: { name: string; sha: string }[] = [{ name: "v0.1.0", sha: baselineSha }],
): ReleasePleaseScm {
  const read = (path: string) => {
    const parsedContent = fixtureFile(path, tags[0]?.name.replace(/^v/, ""));
    return { parsedContent, content: Buffer.from(parsedContent).toString("base64"), sha: "f".repeat(40), mode: "100644" };
  };
  return {
    repository: { owner: "sdablehq", repo: "local-release-test", defaultBranch: "main" },
    async getFileContents(path: string) { return read(path); },
    async getFileContentsOnBranch(path: string) { return read(path); },
    async getFileJson<T>(path: string): Promise<T> { return JSON.parse(read(path).parsedContent) as T; },
    async *releaseIterator() { yield* releases; },
    async *tagIterator() { yield* tags; },
    async *mergeCommitIterator() { yield* commits; },
    async *pullRequestIterator() {},
    async findFilesByFilename() { return []; },
    async findFilesByFilenameAndRef() { return []; },
  } as unknown as ReleasePleaseScm;
}

function product(): ReleaseProduct {
  return {
    id: "app",
    root: "apps/desktop",
    version: "0.1.0",
    manifest: JSON.parse(readFileSync(join(sourceRoot, "apps/desktop/package.json"), "utf8")) as ReleaseProduct["manifest"],
    nativeTargets: [],
    resources: [],
  };
}

test("Release Please supplies the automatic candidate version, changelog and version files", async () => {
  const candidate = await buildReleasePleaseCandidate(product(), mockScm([
    { sha: "c".repeat(40), message: "feat(app): add release candidate flow", files: ["apps/desktop/src/candidate.ts"] },
  ]), "main");
  assert.ok(candidate);
  assert.equal(candidate.version, "0.2.0");
  const paths = candidate.updates.map(update => update.path).sort();
  assert.ok(paths.includes("apps/desktop/version.txt"));
  assert.ok(paths.includes("apps/desktop/CHANGELOG.md"));
  assert.ok(paths.includes("apps/desktop/package.json"));
  assert.ok(paths.includes("apps/desktop/host/tauri.conf.json"));
  assert.ok(paths.includes("apps/desktop/host/Cargo.toml"));
  assert.ok(paths.includes(".release-please-manifest.json"));
});

test("real RP entries produce a verified English release and refresh from the published baseline", async () => {
  const commits = ["feat(app): start dictation", "fix(app): preserve keys", "perf(app): faster startup",
    "docs(app): private docs", "refactor(app): move files", "test(app): private fixture", "chore(app): tooling"];
  const prepare = async (subjects: string[]) => {
    const candidate = await buildReleasePleaseCandidate(product(), mockScm(subjects.map((message, i) => ({
      sha: (i + 1).toString(16).repeat(40), message, files: ["apps/desktop/src/app.ts"],
    }))), "main");
    assert.ok(candidate);
    const update = candidate.updates.find(item => item.path.endsWith("/CHANGELOG.md"))!;
    const targetContent = fixtureFile(update.path);
    return prepareNotesUpdate({ product: "app", version: candidate.version, targetContent, update });
  };
  const first = (await prepare(commits)).updater.updateContent("");
  assert.deepEqual(releaseChangelogErrors(first, "0.2.0"), []);
  assert.match(first, /### English[\s\S]*#### New Features[\s\S]*start dictation/);
  assert.match(first, /#### Bug Fixes[\s\S]*preserve keys/);
  assert.match(first, /#### Improvements[\s\S]*faster startup/);
  assert.match(first, /\/commit\/1111111/);
  assert.doesNotMatch(first, /private docs|move files|private fixture|tooling|简体中文|Important Notes/);
  const next = await prepare([...commits, "fix(app): keep drafts"]);
  const refreshed = next.updater.updateContent(first);
  assert.match(refreshed, /keep drafts/);
  assert.equal(refreshed.match(/start dictation/g)?.length, 1);
  assert.equal(refreshed.match(/Baseline/g)?.length, 1);
  assert.equal(next.updater.updateContent(refreshed), refreshed);
});

test("a desktop fix following v0.2.0 produces a patch release", async () => {
  const candidate = await buildReleasePleaseCandidate({ ...product(), version: "0.2.0" }, mockScm([
    { sha: "d".repeat(40), message: "fix(desktop): follow the system language", files: ["apps/desktop/src/i18n/index.ts"] },
  ], [{ tagName: "v0.2.0", name: "Sdable 0.2.0", sha: baselineSha, notes: "" }],
  [{ name: "v0.2.0", sha: baselineSha }]), "main");
  assert.equal(candidate?.version, "0.2.1");
});

test("Release Please returns no candidate when the product has no releasable changes", async () => {
  const candidate = await buildReleasePleaseCandidate(product(), mockScm([
    { sha: "c".repeat(40), message: "fix(shared): release tooling", files: ["tooling/build/src/release/candidate.ts"] },
  ]), "main");
  assert.equal(candidate, undefined);
});

test("automatic updates write every version file before the candidate is opened", async () => {
  const candidate = await buildReleasePleaseCandidate(product(), mockScm([
    { sha: "c".repeat(40), message: "feat(app): add release candidate flow", files: ["apps/desktop/src/candidate.ts"] },
  ]), "main");
  assert.ok(candidate);
  const root = mkdtempSync(join(tmpdir(), "sdable-release-updates-"));
  try {
    for (const path of [
      "apps/desktop/version.txt",
      "apps/desktop/package.json",
      "apps/desktop/CHANGELOG.md",
      "apps/desktop/host/tauri.conf.json",
      "apps/desktop/host/Cargo.toml",
      "Cargo.lock",
      ".release-please-manifest.json",
    ]) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), fixtureFile(path));
    }
    applyReleaseUpdates(root, augmentReleasePleaseUpdates(product(), candidate.version, candidate.updates));
    assert.equal(readFileSync(join(root, "apps/desktop/version.txt"), "utf8").trim(), "0.2.0");
    assert.equal(JSON.parse(readFileSync(join(root, "apps/desktop/package.json"), "utf8")).version, "0.2.0");
    assert.equal(JSON.parse(readFileSync(join(root, "apps/desktop/host/tauri.conf.json"), "utf8")).version, "0.2.0");
    assert.match(readFileSync(join(root, "apps/desktop/host/Cargo.toml"), "utf8"), /^version = "0\.2\.0"$/m);
    assert.match(readFileSync(join(root, "Cargo.lock"), "utf8"), /name = "sdable-desktop"\nversion = "0\.2\.0"/);
    assert.match(readFileSync(join(root, "apps/desktop/CHANGELOG.md"), "utf8"), /## \[?0\.2\.0/);
    assert.equal(JSON.parse(readFileSync(join(root, ".release-please-manifest.json"), "utf8"))["apps/desktop"], "0.2.0");
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

function connectorProduct(): ReleaseProduct {
  return {
    id: "connector-catalog",
    root: "connectors/catalog",
    version: "0.1.2",
    manifest: JSON.parse(readFileSync(join(sourceRoot, "connectors/catalog/package.json"), "utf8")) as ReleaseProduct["manifest"],
    nativeTargets: [],
    resources: [],
  };
}

test("a missing product tag uses the audited launch commit as the Release Please range", async () => {
  const commit = "c".repeat(40);
  const candidate = await buildReleasePleaseCandidate(connectorProduct(), mockScm([
    { sha: commit, message: "fix(connector-catalog): update registry", files: ["connectors/catalog/catalog.json"] },
    { sha: baselineSha, message: "fix(connector-catalog): launch baseline note", files: ["connectors/catalog/version.txt"] },
  ], [], []), "main", baselineSha);
  assert.ok(candidate);
  assert.equal(candidate.version, "0.1.3");
  const changelogUpdate = candidate.updates.find(update => update.path === "connectors/catalog/CHANGELOG.md");
  assert.ok(changelogUpdate);
  const updated = changelogUpdate.updater.updateContent(readFileSync(join(sourceRoot, "connectors/catalog/CHANGELOG.md"), "utf8"));
  assert.match(updated, /update registry/);
  assert.doesNotMatch(updated, /launch baseline note/);
});
