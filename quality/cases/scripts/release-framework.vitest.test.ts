import assert from "node:assert/strict";
import { test } from "vitest";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { runSelectedReleasePlease, type ReleasePleaseScm } from "../../../tooling/build/src/release/release-please.ts";
import { parseNameStatus } from "../../../tooling/build/src/release/git.ts";
import { deriveReleaseSets, type ReleaseFramework, type ReleaseProduct, type WorkspacePackage } from "../../../tooling/build/src/release/framework.ts";

const root = "/fixture";
function pkg(name: string, path: string, dependencies: string[] = []): WorkspacePackage {
  return { name, root: path, manifest: { name }, workspaceDependencies: dependencies };
}
function product(id: string, path: string): ReleaseProduct {
  return { id, root: path, version: "0.1.0", manifest: { name: `@sdable/${id}` }, nativeTargets: [], resources: [] };
}
function fixture(): ReleaseFramework {
  return {
    root,
    config: { "separate-pull-requests": true, packages: {} },
    packages: new Map([
      ["desktop", pkg("desktop", "apps/desktop", ["contracts", "brand", "build"])],
      ["web", pkg("web", "previews/web", ["service", "build"])],
      ["tauri", pkg("tauri", "previews/tauri", ["service", "contracts", "brand", "build"])],
      ["service", pkg("service", "packages/service-runtime", ["contracts"])],
      ["contracts", pkg("contracts", "packages/preview-contracts")],
      ["brand", pkg("brand", "assets/brand")],
      ["build", pkg("build", "tooling/build")],
    ]),
    products: new Map([
      ["app", product("app", "apps/desktop")],
      ["preview-web", product("preview-web", "previews/web")],
      ["preview-tauri", product("preview-tauri", "previews/tauri")],
    ]),
    native: new Map([
      ["crates/sdable-core", new Set(["app", "preview-web", "preview-tauri"])],
      ["previews/web/native", new Set(["preview-web"])],
    ]),
  };
}

test("workspace reverse consumers form the validation set without compelling release", () => {
  const framework = fixture();
  const impact = deriveReleaseSets([{ status: "M", after: "packages/preview-contracts/src/browser.ts" }], framework);
  assert.deepEqual(impact.validationSet, ["app", "preview-tauri", "preview-web"]);
  assert.deepEqual(impact.selectedReleaseSet, []);
  assert.deepEqual(impact.unknown, []);
});

test("brand and native targets reach only their declared consumers", () => {
  const framework = fixture();
  assert.deepEqual(deriveReleaseSets([{ status: "M", after: "assets/brand/icon.svg" }], framework).validationSet, ["app", "preview-tauri"]);
  assert.deepEqual(deriveReleaseSets([{ status: "M", after: "previews/web/native/Sources/main.swift" }], framework).validationSet, ["preview-web"]);
  assert.deepEqual(deriveReleaseSets([{ status: "M", after: "crates/sdable-core/src/lib.rs" }], framework).validationSet, ["app", "preview-tauri", "preview-web"]);
});

test("declared shipped legal resources retain real consumers", () => {
  const framework = fixture();
  for (const product of framework.products.values()) {
    const manifest = JSON.parse(readFileSync(new URL(`../../../${product.root}/package.json`, import.meta.url), "utf8"));
    product.resources = manifest.sdableDelivery.resources ?? [];
  }
  for (const [path, expected] of [
    ["LICENSE", ["app", "preview-tauri", "preview-web"]],
    ["TRADEMARK.md", ["app", "preview-tauri", "preview-web"]],
    ["THIRD_PARTY_NOTICES.md", ["app", "preview-tauri", "preview-web"]],
  ] as const) {
    const impact = deriveReleaseSets([{ status: "M", after: path }], framework);
    assert.deepEqual(impact.validationSet, expected);
    assert.deepEqual(impact.selectedReleaseSet, []);
    assert.deepEqual(impact.unknown, []);
  }
});

test("delete and rename inspect baseline source and current destination", () => {
  const current = fixture();
  const baseline = fixture();
  const impact = deriveReleaseSets([
    { status: "D", before: "previews/web/src/removed.ts" },
    { status: "R100", before: "apps/desktop/src/moved.ts", after: "previews/tauri/src/moved.ts" },
  ], current, baseline);
  assert.deepEqual(impact.validationSet, ["app", "preview-tauri", "preview-web"]);
  assert.deepEqual(impact.unknown, []);
  assert.ok(impact.causes.app?.includes("R100:apps/desktop/src/moved.ts"));
  assert.ok(impact.causes["preview-tauri"]?.includes("R100:previews/tauri/src/moved.ts"));
});

test("Git name-status parser retains delete and both rename endpoints", () => {
  assert.deepEqual(parseNameStatus(Buffer.from("D\0previews/web/src/gone.ts\0R100\0apps/desktop/src/old.ts\0previews/tauri/src/new.ts\0")), [
    { status: "D", before: "previews/web/src/gone.ts" },
    { status: "R100", before: "apps/desktop/src/old.ts", after: "previews/tauri/src/new.ts" },
  ]);
});

test("workspace declaration validates current consumers", () => {
  const impact = deriveReleaseSets([
    { status: "M", after: "pnpm-workspace.yaml" },
  ], fixture());
  assert.deepEqual(impact.validationSet, ["app", "preview-tauri", "preview-web"]);
  assert.deepEqual(impact.unknown, []);
});

test("explicit product intent is independent from the validation closure", () => {
  const impact = deriveReleaseSets([
    { status: "M", after: "tooling/build/src/archive.ts" },
    { status: "A", after: "previews/tauri/changes/selected.json" },
  ], fixture());
  assert.deepEqual(impact.validationSet, ["app", "preview-tauri", "preview-web"]);
  assert.deepEqual(impact.selectedReleaseSet, ["preview-tauri"]);
});

test("unowned production input fails closed", () => {
  const impact = deriveReleaseSets([{ status: "A", after: "modules/unknown/entry.ts" }], fixture());
  assert.deepEqual(impact.unknown, ["modules/unknown/entry.ts"]);
});


const sourceRoot = fileURLToPath(new URL("../../../", import.meta.url));
type ReleaseCommit = { sha: string; message: string; files: string[] };
type RemotePullRequest = Awaited<ReturnType<ReleasePleaseScm["createPullRequest"]>>;

function releaseFixture() {
  const framework = fixture();
  framework.config = JSON.parse(readFileSync(join(sourceRoot, "release-please-config.json"), "utf8")) as typeof framework.config;
  for (const product of framework.products.values()) {
    product.manifest = JSON.parse(readFileSync(join(sourceRoot, product.root, "package.json"), "utf8")) as typeof product.manifest;
    product.version = product.manifest.version!;
  }
  return framework;
}

function mockScm(commits: ReleaseCommit[], failCreateOnce = false) {
  const calls = { creates: 0, updates: 0, reads: [] as string[] };
  const open: RemotePullRequest[] = [];
  const read = (path: string) => {
    calls.reads.push(path);
    const parsedContent = readFileSync(join(sourceRoot, path), "utf8");
    return { parsedContent, content: Buffer.from(parsedContent).toString("base64"), sha: "f".repeat(40), mode: "100644" };
  };
  const scm = {
    repository: { owner: "sdablehq", repo: "local-release-test", defaultBranch: "fixture" },
    async getFileContents(path: string) { return read(path); },
    async getFileContentsOnBranch(path: string) { return read(path); },
    async getFileJson<T>(path: string): Promise<T> { return JSON.parse(read(path).parsedContent) as T; },
    async *releaseIterator() {},
    async *tagIterator() {},
    async *mergeCommitIterator() { yield* commits; },
    async *pullRequestIterator(_branch: string, status: string) { if (status === "OPEN") yield* open; },
    async findFilesByFilename() { return []; },
    async findFilesByFilenameAndRef() { return []; },
    async createPullRequest(pr: Parameters<ReleasePleaseScm["createPullRequest"]>[0]) {
      calls.creates++;
      if (failCreateOnce) { failCreateOnce = false; throw new Error("SCM unavailable before PR creation"); }
      const created = { ...pr, number: open.length + 1 };
      open.push(created);
      return created;
    },
    async updatePullRequest(number: number, pr: Parameters<ReleasePleaseScm["updatePullRequest"]>[1]) {
      calls.updates++;
      const previous = open.find(item => item.number === number)!;
      return { ...previous, title: pr.title.toString(), body: pr.body.toString() };
    },
  } as unknown as ReleasePleaseScm;
  return { scm, calls };
}

function sharedReleaseCommits(selected: string[]): ReleaseCommit[] {
  return [{ sha: "2".repeat(40), message: "fix(previews): adapt the shared service interface", files: [
    "packages/service-runtime/src/dispatcher.ts",
    "previews/web/src/worker.ts",
    "previews/tauri/src/provider.ts",
    ...selected.map(product => `previews/${product}/changes/shared-protocol.json`),
  ] }];
}
function impactFor(commits: ReleaseCommit[], framework: ReleaseFramework) {
  return deriveReleaseSets(commits.flatMap(commit => commit.files.map(after => ({ status: "M", after }))), framework);
}

test("breaking footer is consumed for selected 0.x products", async () => {
  const framework = releaseFixture();
  const message = "feat(app)!: change protocol\n\nBREAKING CHANGE: old clients must upgrade\n\nSdable-Accept: change:fixture";
  const files = ["previews/web/changes/selected.json", "previews/tauri/changes/selected.json"];
  const commits = [{ sha: "8".repeat(40), message, files }];
  const { scm, calls } = mockScm(commits);
  const { candidates } = await runSelectedReleasePlease(framework, impactFor(commits, framework), scm, "fixture", true);
  assert.deepEqual(candidates.map(pr => pr.version!.toString()), ["0.2.0", "0.2.0"]);
  for (const pr of candidates) assert.match(pr.body.toString(), /old clients must upgrade/);
  assert.equal(calls.creates + calls.updates, 0);

});

test("Release Please consumes explicit selection before generating versions, changelogs and PRs", async () => {
  const framework = releaseFixture();
  const commits = sharedReleaseCommits(["tauri"]);
  const impact = impactFor(commits, framework);
  const { scm, calls } = mockScm(commits);
  assert.deepEqual(impact.validationSet, ["preview-tauri", "preview-web"]);
  assert.deepEqual(impact.selectedReleaseSet, ["preview-tauri"]);
  const { candidates } = await runSelectedReleasePlease(framework, impact, scm, "fixture", true);
  assert.equal(candidates.length, 1);
  const pr = candidates[0]!;
  assert.match(pr.title.toString(), /release preview-tauri /);
  assert.ok(pr.updates.some(update => update.path === "previews/tauri/CHANGELOG.md"));
  assert.ok(pr.updates.some(update => update.path === "previews/tauri/version.txt"));
  assert.ok(pr.updates.every(update => update.path.startsWith("previews/tauri/") || update.path === ".release-please-manifest.json"));
  const previous = JSON.parse(readFileSync(join(sourceRoot, ".release-please-manifest.json"), "utf8")) as Record<string, string>;
  const manifestUpdate = pr.updates.find(update => update.path === ".release-please-manifest.json")!;
  const updated = JSON.parse(manifestUpdate.updater.updateContent(JSON.stringify(previous))) as Record<string, string>;
  assert.deepEqual(updated, { ...previous, "previews/tauri": pr.version!.toString() });
  assert.equal(calls.creates, 0);
});

test("Release Please receives no unselected products and can release two explicitly selected products", async () => {
  const framework = releaseFixture();
  for (const selected of [[], ["tauri", "web"]]) {
    const commits = sharedReleaseCommits(selected);
    const { scm, calls } = mockScm(commits);
    const result = await runSelectedReleasePlease(framework, impactFor(commits, framework), scm, "fixture", true);
    assert.equal(result.candidates.length, selected.length);
    if (selected.length === 0) assert.deepEqual(calls.reads, []);
    else assert.deepEqual(result.candidates.map(pr => pr.title.getComponent()).sort(), ["preview-tauri", "preview-web"]);
  }
});

test("selected production entry retains Release Please creation, failure and existing PR recovery", async () => {
  const framework = releaseFixture();
  const commits = sharedReleaseCommits(["tauri"]);
  const impact = impactFor(commits, framework);
  const { scm, calls } = mockScm(commits, true);
  await assert.rejects(runSelectedReleasePlease(framework, impact, scm, "fixture", false), /SCM unavailable/);
  assert.equal(calls.creates, 1);
  const retry = await runSelectedReleasePlease(framework, impact, scm, "fixture", false);
  assert.equal(retry.pullRequests.length, 1);
  assert.match(retry.pullRequests[0]!.title, /release preview-tauri /);
  await runSelectedReleasePlease(framework, impact, scm, "fixture", false);
  assert.equal(calls.creates, 2);
  assert.equal(calls.updates, 1);
});
