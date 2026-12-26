import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { createServer, type IncomingMessage, type ServerResponse } from "node:http";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { spawnSync } from "node:child_process";
import { test, vi } from "vitest";
import { ReleaseCandidateError } from "../../../tooling/build/src/release/candidate.ts";
import {
  decideAppReleaseDelivery,
  deliverAppDraft,
  inspectAppReleaseSource,
  renderAppDraftBody,
  resolveRetainedMaterialSource,
  sha256Hex,
  type AppDraftAsset,
  type AppDraftGateway,
  type AppDraftRelease,
} from "../../../tooling/build/src/release/app-release.ts";
import { createGitHubDraftGateway } from "../../../tooling/build/src/release/app-release-github.ts";
import { runAppReleaseCommand } from "../../../tooling/build/src/release/app-release-cli.ts";
import {
  notarizationCredentials,
  notarizeInstallerImages,
  type CommandOutput,
  type CommandRunner,
} from "../../../tooling/build/src/release/notarize-dmg.ts";

const identity = ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid"];
const commitA = "a".repeat(40);
const commitB = "b".repeat(40);

function git(root: string, args: readonly string[]): string {
  const result = spawnSync("git", [...identity, ...args], { cwd: root, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}

function write(root: string, path: string, content: string): void {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), content);
}

function product(root: string, id: string, path: string, version: string, app = false): void {
  write(root, `${path}/version.txt`, `${version}\n`);
  write(root, `${path}/CHANGELOG.md`, `# ${id} changelog\n\n## ${version}\n\n### English\n\n- fixture change\n\n### 简体中文\n\n- 示例变更\n`);
  write(root, `${path}/package.json`, `${JSON.stringify({ name: `@sdable/${id}`, version, sdableDelivery: { id } }, null, 2)}\n`);
  if (app) {
    write(root, `${path}/host/tauri.conf.json`, `${JSON.stringify({ version }, null, 2)}\n`);
    write(root, `${path}/host/Cargo.toml`, `[package]\nname = "sdable-desktop"\nversion = "${version}"\n`);
  }
}

function appRepository(version = "0.1.1"): { root: string; commit: string } {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "sdable-app-release-")));
  git(root, ["init", "--initial-branch=main"]);
  write(root, "package.json", `${JSON.stringify({ name: "fixture", private: true }, null, 2)}\n`);
  write(root, "pnpm-workspace.yaml", "packages:\n  - \"apps/desktop\"\n  - \"previews/web\"\n  - \"previews/tauri\"\n  - \"connectors/catalog\"\n");
  write(root, "Cargo.lock", `[[package]]\nname = "sdable-desktop"\nversion = "${version}"\n`);
  write(root, "release-please-config.json", `${JSON.stringify({
    "separate-pull-requests": true,
    packages: {
      "apps/desktop": {
        component: "app",
        "release-type": "simple",
        "include-component-in-tag": false,
        "initial-version": "0.1.0",
        "version-file": "version.txt",
        "extra-files": [
          { type: "json", path: "/apps/desktop/package.json", jsonpath: "$.version" },
          { type: "json", path: "/apps/desktop/host/tauri.conf.json", jsonpath: "$.version" },
          { type: "toml", path: "/apps/desktop/host/Cargo.toml", jsonpath: "$.package.version" },
        ],
      },
      "previews/web": { component: "preview-web", "release-type": "simple", "initial-version": "0.1.0", "version-file": "version.txt",
        "extra-files": [{ type: "json", path: "/previews/web/package.json", jsonpath: "$.version" }] },
      "previews/tauri": { component: "preview-tauri", "release-type": "simple", "initial-version": "0.1.0", "version-file": "version.txt",
        "extra-files": [{ type: "json", path: "/previews/tauri/package.json", jsonpath: "$.version" }] },
      "connectors/catalog": { component: "connector-catalog", "release-type": "simple", "initial-version": "0.1.0", "version-file": "version.txt",
        "extra-files": [{ type: "json", path: "/connectors/catalog/package.json", jsonpath: "$.version" }] },
    },
  }, null, 2)}\n`);
  write(root, ".release-please-manifest.json", `${JSON.stringify({
    "apps/desktop": version,
    "previews/web": version,
    "previews/tauri": version,
    "connectors/catalog": version,
  }, null, 2)}\n`);
  product(root, "app", "apps/desktop", version, true);
  product(root, "preview-web", "previews/web", version);
  product(root, "preview-tauri", "previews/tauri", version);
  product(root, "connector-catalog", "connectors/catalog", version);
  git(root, ["add", "-A"]);
  git(root, ["commit", "--no-verify", "-m", "chore(release): app fixture"]);
  return { root, commit: git(root, ["rev-parse", "HEAD"]) };
}

test("native release candidates agree on version and notes across checkout line endings", () => {
  const { root, commit } = appRepository();
  try {
    const expected = inspectAppReleaseSource({ root, commit });
    for (const file of ["Cargo.lock", "apps/desktop/CHANGELOG.md"]) {
      write(root, file, readFileSync(join(root, file), "utf8").replace(/\r?\n/g, "\r\n"));
    }
    assert.deepEqual(inspectAppReleaseSource({ root, commit }), expected);
  } finally { rmSync(root, { recursive: true, force: true }); }
});

function releaseConflict(error: unknown, kind: string): boolean {
  return error instanceof ReleaseCandidateError && error.code === "release_conflict" && error.data.kind === kind;
}

function fakeGateway(seed: {
  readonly tagCommit?: string;
  readonly release?: AppDraftRelease;
  readonly existing?: readonly { readonly asset: AppDraftAsset; readonly content: Uint8Array }[];
  readonly failUploadBeforeStore?: boolean;
  readonly failUploadAfterStore?: boolean;
  readonly failUploadAttempts?: number;
  readonly failRefresh?: boolean;
} = {}): {
  gateway: AppDraftGateway;
  uploads: { name: string; content: Uint8Array }[];
  downloads: number[];
  created: { tag: string; commit: string; name: string; body: string }[];
  bodies: string[];
} {
  const uploads: { name: string; content: Uint8Array }[] = [];
  const downloads: number[] = [];
  const created: { tag: string; commit: string; name: string; body: string }[] = [];
  const bodies: string[] = [];
  const blobs = new Map<number, Uint8Array>();
  for (const item of seed.existing ?? []) blobs.set(item.asset.id, item.content);
  let release = seed.release;
  let nextId = 100;
  let uploadCount = 0;
  const gateway: AppDraftGateway = {
    async findRelease(tag) {
      return release?.tag === tag ? release : undefined;
    },
    async tagCommit() {
      return seed.tagCommit;
    },
    async createDraft(input) {
      created.push(input);
      release = {
        id: 7,
        tag: input.tag,
        draft: true,
        targetCommitish: input.commit,
        url: "https://github.com/sdablehq/sdable/releases/7",
        assets: [],
      };
      return release;
    },
    async refreshRelease(releaseId) {
      if (seed.failRefresh) throw new Error("refresh down");
      if (!release || release.id !== releaseId) throw new Error("release missing");
      return release;
    },
    async updateBody(_releaseId, body) {
      bodies.push(body);
    },
    async uploadAsset(releaseId, name, content) {
      uploads.push({ name, content });
      uploadCount += 1;
      if (seed.failUploadBeforeStore) throw new Error("network down");
      if (seed.failUploadAttempts !== undefined && uploadCount <= seed.failUploadAttempts) {
        throw new Error("network down");
      }
      const asset: AppDraftAsset = {
        id: nextId++,
        name,
        size: content.byteLength,
        state: "uploaded",
        digest: `sha256:${sha256Hex(content)}`,
      };
      blobs.set(asset.id, content);
      release = { ...release!, id: releaseId, assets: [...release!.assets.filter(item => item.name !== name), asset] };
      if (seed.failUploadAfterStore) throw new Error("response lost");
    },
    async downloadAsset(assetId) {
      downloads.push(assetId);
      const content = blobs.get(assetId);
      if (!content) throw new Error("asset missing");
      return content;
    },
  };
  return { gateway, uploads, downloads, created, bodies };
}

function draftRelease(input: {
  readonly tag?: string;
  readonly draft?: boolean;
  readonly targetCommitish?: string;
  readonly assets?: readonly AppDraftAsset[];
} = {}): AppDraftRelease {
  return {
    id: 7,
    tag: input.tag ?? "v0.1.1",
    draft: input.draft ?? true,
    targetCommitish: input.targetCommitish ?? commitA,
    url: "https://github.com/sdablehq/sdable/releases/7",
    assets: input.assets ?? [],
  };
}

test("only a merged App release candidate or an explicit commit requests a production DMG", () => {
  assert.deepEqual(decideAppReleaseDelivery({
    eventName: "pull_request", action: "closed", merged: true,
    headRef: "release-candidate--app", baseRef: "main",
    headRepository: "sdablehq/sdable", repository: "sdablehq/sdable",
    mergeCommitSha: commitA,
  }), { deliver: true, commit: commitA, reason: "App 发布候选已合入 main" });

  assert.equal(decideAppReleaseDelivery({ eventName: "pull_request", action: "closed", merged: false, headRef: "release-candidate--app", baseRef: "main" }).deliver, false);
  assert.equal(decideAppReleaseDelivery({ eventName: "pull_request", action: "closed", merged: true, headRef: "feature/work", baseRef: "main", mergeCommitSha: commitA }).deliver, false);
  assert.equal(decideAppReleaseDelivery({ eventName: "pull_request", action: "closed", merged: true, headRef: "release-candidate--connector-catalog", baseRef: "main", mergeCommitSha: commitA }).deliver, false);
  assert.equal(decideAppReleaseDelivery({ eventName: "pull_request", action: "synchronize", merged: true, headRef: "release-candidate--app", baseRef: "main" }).deliver, false);
  assert.equal(decideAppReleaseDelivery({ eventName: "pull_request", action: "closed", merged: true, headRef: "release-candidate--app", baseRef: "release" }).deliver, false);
  assert.equal(decideAppReleaseDelivery({ eventName: "pull_request", action: "closed", merged: true, headRef: "release-candidate--app", baseRef: "main", repository: "sdablehq/sdable", headRepository: "fork/sdable", mergeCommitSha: commitA }).deliver, false);
  assert.equal(decideAppReleaseDelivery({ eventName: "push" }).deliver, false);

  assert.deepEqual(decideAppReleaseDelivery({ eventName: "workflow_dispatch", inputCommit: commitB }), {
    deliver: true,
    commit: commitB,
    reason: "手动对原提交重新交付",
  });
  assert.throws(
    () => decideAppReleaseDelivery({ eventName: "workflow_dispatch", inputCommit: "main" }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "invalid_commit",
  );
  assert.throws(
    () => decideAppReleaseDelivery({ eventName: "pull_request", action: "closed", merged: true, headRef: "release-candidate--app", baseRef: "main", mergeCommitSha: null }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "invalid_commit",
  );
});

test("retained build material is restored on a re-run or an explicit run, not a fresh build", () => {
  assert.deepEqual(resolveRetainedMaterialSource({
    eventName: "pull_request", materialRunId: undefined, runAttempt: "1", runId: "100",
  }), { restore: false, reason: "fresh_run" });
  assert.deepEqual(resolveRetainedMaterialSource({
    eventName: "pull_request", materialRunId: undefined, runAttempt: "2", runId: "100",
  }), { restore: true, runId: "100", reason: "rerun" });
  assert.deepEqual(resolveRetainedMaterialSource({
    eventName: "workflow_dispatch", materialRunId: "42", runAttempt: "1", runId: "100",
  }), { restore: true, runId: "42", reason: "manual_run" });
  assert.deepEqual(resolveRetainedMaterialSource({
    eventName: "workflow_dispatch", materialRunId: "", runAttempt: "1", runId: "100",
  }), { restore: false, reason: "fresh_run" });
  assert.deepEqual(resolveRetainedMaterialSource({
    eventName: "workflow_dispatch", materialRunId: undefined, runAttempt: "2", runId: "100",
  }), { restore: true, runId: "100", reason: "rerun" });
  assert.throws(
    () => resolveRetainedMaterialSource({ eventName: "workflow_dispatch", materialRunId: "not-a-run", runAttempt: "1", runId: "100" }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "invalid_run_id",
  );
  assert.throws(
    () => resolveRetainedMaterialSource({ eventName: "pull_request", materialRunId: undefined, runAttempt: "2", runId: undefined }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "invalid_run_id",
  );
});

test("the CLI exposes the retained material source to the workflow outputs", async t => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "sdable-app-retained-")));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const output = join(root, "output");
  writeFileSync(output, "");
  await runAppReleaseCommand(["retained-source"], root, {
    GITHUB_EVENT_NAME: "pull_request",
    GITHUB_RUN_ATTEMPT: "2",
    GITHUB_RUN_ID: "777",
    GITHUB_OUTPUT: output,
  });
  assert.equal(readFileSync(output, "utf8"), "restore=true\nrunId=777\n");

  writeFileSync(output, "");
  await runAppReleaseCommand(["retained-source"], root, {
    GITHUB_EVENT_NAME: "pull_request",
    GITHUB_RUN_ATTEMPT: "1",
    GITHUB_RUN_ID: "777",
    GITHUB_OUTPUT: output,
  });
  assert.equal(readFileSync(output, "utf8"), "restore=false\n");
});

test("draft body records the merged commit, finalized notes, asset and verified digest", () => {
  const body = renderAppDraftBody({
    version: "0.1.1",
    commit: commitA,
    notes: "## 0.1.1\n\n- 用户可见说明",
    assetName: "Sdable_0.1.1_aarch64.dmg",
    sha256: "c".repeat(64),
    runUrl: "https://github.com/sdablehq/sdable/actions/runs/1",
  });
  assert.match(body, /0\.1\.1/);
  assert.match(body, new RegExp(commitA));
  assert.match(body, /用户可见说明/);
  assert.match(body, /Sdable_0\.1\.1_aarch64\.dmg/);
  assert.match(body, new RegExp("c".repeat(64)));
  assert.doesNotMatch(body, /actions\/runs\/1|构建记录|Local build|本机构建/);
  assert.match(body, /<details>\n<summary>Download verification/);
  assert.match(body, /Installer · 安装包/);
  assert.doesNotMatch(body, /Publish release|此草稿/);
});

test("a new verified DMG is delivered as a draft and its remote bytes are checked", async () => {
  const content = Buffer.from("verified installer bytes");
  const remote = fakeGateway();
  const result = await deliverAppDraft({
    version: "0.1.1",
    commit: commitA,
    assetName: "Sdable_0.1.1_aarch64.dmg",
    content,
    body: "draft body",
  }, remote.gateway);
  assert.deepEqual(result, {
    status: "created",
    releaseUrl: "https://github.com/sdablehq/sdable/releases/7",
    assetName: "Sdable_0.1.1_aarch64.dmg",
    sha256: sha256Hex(content),
  });
  assert.equal(remote.created[0]?.tag, "v0.1.1");
  assert.equal(remote.created[0]?.commit, commitA);
  assert.equal(remote.created[0]?.name, "Sdable 0.1.1");
  assert.equal(remote.uploads.length, 1);
  assert.equal(remote.downloads.length, 1);
  assert.deepEqual(remote.bodies, []);
});

test("an existing draft with the same commit and digest is reused without uploading again", async () => {
  const content = Buffer.from("verified installer bytes");
  const asset: AppDraftAsset = {
    id: 9,
    name: "Sdable_0.1.1_aarch64.dmg",
    size: content.byteLength,
    state: "uploaded",
    digest: `sha256:${sha256Hex(content)}`,
  };
  const remote = fakeGateway({
    release: draftRelease({ assets: [asset] }),
    existing: [{ asset, content }],
  });
  const result = await deliverAppDraft({
    version: "0.1.1",
    commit: commitA,
    assetName: asset.name,
    content,
    body: "draft body",
  }, remote.gateway);
  assert.equal(result.status, "reused");
  assert.equal(remote.uploads.length, 0);
  assert.equal(remote.created.length, 0);
  assert.equal(remote.downloads.length, 1);
  assert.deepEqual(remote.bodies, ["draft body"]);
});

test("a draft with a missing attachment is completed from the same verified bytes", async () => {
  const content = Buffer.from("verified installer bytes");
  const remote = fakeGateway({ release: draftRelease() });
  const result = await deliverAppDraft({
    version: "0.1.1",
    commit: commitA,
    assetName: "Sdable_0.1.1_aarch64.dmg",
    content,
    body: "draft body",
  }, remote.gateway);
  assert.equal(result.status, "completed");
  assert.equal(remote.created.length, 0);
  assert.equal(remote.uploads.length, 1);
  assert.deepEqual(remote.bodies, ["draft body"]);
});

test("an unknown upload response is settled by reading the remote attachment back", async () => {
  const content = Buffer.from("verified installer bytes");
  const remote = fakeGateway({ release: draftRelease(), failUploadAfterStore: true });
  const result = await deliverAppDraft({
    version: "0.1.1",
    commit: commitA,
    assetName: "Sdable_0.1.1_aarch64.dmg",
    content,
    body: "draft body",
  }, remote.gateway);
  assert.equal(result.status, "completed");
  assert.equal(remote.uploads.length, 1);
  assert.equal(remote.downloads.length, 1);
  assert.deepEqual(remote.bodies, ["draft body"]);
});

test("a lost upload with no remote attachment is retried with the same verified bytes", async () => {
  const content = Buffer.from("verified installer bytes");
  const remote = fakeGateway({ release: draftRelease(), failUploadAttempts: 1 });
  const result = await deliverAppDraft({
    version: "0.1.1",
    commit: commitA,
    assetName: "Sdable_0.1.1_aarch64.dmg",
    content,
    body: "draft body",
  }, remote.gateway);
  assert.equal(result.status, "completed");
  assert.equal(remote.uploads.length, 2);
  assert.deepEqual(remote.uploads.map(item => item.content), [content, content]);
  assert.equal(remote.downloads.length, 1);
  assert.deepEqual(remote.bodies, ["draft body"]);
});

test("a lost upload with no remote attachment reports failure without claiming delivery", async () => {
  const remote = fakeGateway({ release: draftRelease(), failUploadBeforeStore: true });
  await assert.rejects(
    deliverAppDraft({
      version: "0.1.1",
      commit: commitA,
      assetName: "Sdable_0.1.1_aarch64.dmg",
      content: Buffer.from("verified installer bytes"),
      body: "draft body",
    }, remote.gateway),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "upload_failed",
  );
  assert.equal(remote.uploads.length, 2);
  assert.deepEqual(remote.bodies, []);
});

test("an unrecoverable upload keeps the original error when the remote read-back fails", async () => {
  const remote = fakeGateway({ release: draftRelease(), failUploadBeforeStore: true, failRefresh: true });
  let captured: unknown;
  try {
    await deliverAppDraft({
      version: "0.1.1",
      commit: commitA,
      assetName: "Sdable_0.1.1_aarch64.dmg",
      content: Buffer.from("verified installer bytes"),
      body: "draft body",
    }, remote.gateway);
  } catch (error) {
    captured = error;
  }
  assert.ok(captured instanceof ReleaseCandidateError);
  assert.equal(captured.code, "upload_failed");
  assert.equal(captured.data.refresh, "refresh down");
  assert.equal(captured.cause instanceof Error ? captured.cause.message : undefined, "network down");
});

test("published, retargeted, differently named and digest-conflicting remote state is preserved", async () => {
  const content = Buffer.from("verified installer bytes");
  const input = {
    version: "0.1.1",
    commit: commitA,
    assetName: "Sdable_0.1.1_aarch64.dmg",
    content,
    body: "draft body",
  };

  const published = fakeGateway({ release: draftRelease({ draft: false }) });
  await assert.rejects(deliverAppDraft(input, published.gateway), (error: unknown) => releaseConflict(error, "published_release"));
  assert.equal(published.uploads.length, 0);
  assert.deepEqual(published.bodies, []);

  const retargeted = fakeGateway({ release: draftRelease({ targetCommitish: commitB }) });
  await assert.rejects(deliverAppDraft(input, retargeted.gateway), (error: unknown) => releaseConflict(error, "target_commit"));
  assert.equal(retargeted.uploads.length, 0);
  assert.deepEqual(retargeted.bodies, []);

  const tagged = fakeGateway({ tagCommit: commitB });
  await assert.rejects(deliverAppDraft(input, tagged.gateway), (error: unknown) => releaseConflict(error, "tag_target"));
  assert.equal(tagged.uploads.length, 0);
  assert.deepEqual(tagged.bodies, []);

  const wrongDigest: AppDraftAsset = {
    id: 9,
    name: input.assetName,
    size: content.byteLength,
    state: "uploaded",
    digest: `sha256:${"d".repeat(64)}`,
  };
  const conflicting = fakeGateway({
    release: draftRelease({ assets: [wrongDigest] }),
    existing: [{ asset: wrongDigest, content }],
  });
  await assert.rejects(deliverAppDraft(input, conflicting.gateway), (error: unknown) => releaseConflict(error, "asset_digest"));
  assert.equal(conflicting.uploads.length, 0);
  assert.deepEqual(conflicting.bodies, []);

  const partial: AppDraftAsset = {
    id: 9,
    name: input.assetName,
    size: content.byteLength,
    state: "starter",
  };
  const incomplete = fakeGateway({
    release: draftRelease({ assets: [partial] }),
    existing: [{ asset: partial, content }],
  });
  await assert.rejects(deliverAppDraft(input, incomplete.gateway), (error: unknown) => releaseConflict(error, "asset_state"));
  assert.equal(incomplete.uploads.length, 0);
  assert.deepEqual(incomplete.bodies, []);
});

test("release source verification binds the checkout, version files and finalized notes", async t => {
  const { root, commit } = appRepository("0.1.1");
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const source = inspectAppReleaseSource({ root, commit, containedIn: "main" });
  assert.equal(source.version, "0.1.1");
  assert.match(source.notes, /## 0\.1\.1/);
  assert.match(source.notes, /fixture change/);

  assert.throws(
    () => inspectAppReleaseSource({ root, commit: "e".repeat(40) }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "source_mismatch",
  );

  git(root, ["checkout", "-b", "unmerged"]);
  write(root, "apps/desktop/notes.txt", "unmerged\n");
  git(root, ["add", "-A"]);
  git(root, ["commit", "--no-verify", "-m", "chore: unmerged"]);
  const unmerged = git(root, ["rev-parse", "HEAD"]);
  assert.throws(
    () => inspectAppReleaseSource({ root, commit: unmerged, containedIn: "main" }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "commit_not_on_target",
  );

  git(root, ["checkout", "main"]);
  write(root, "apps/desktop/package.json", `${JSON.stringify({ name: "@sdable/desktop", version: "0.1.2", sdableDelivery: { id: "app" } }, null, 2)}\n`);
  git(root, ["add", "-A"]);
  git(root, ["commit", "--no-verify", "-m", "chore: break version"]);
  const broken = git(root, ["rev-parse", "HEAD"]);
  assert.throws(
    () => inspectAppReleaseSource({ root, commit: broken, containedIn: "main" }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "release_source_invalid",
  );
});

test("the CLI verify command prints the merge commit version for the workflow output", async t => {
  const { root, commit } = appRepository("0.1.1");
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const writes: string[] = [];
  const spy = vi.spyOn(process.stdout, "write").mockImplementation((chunk: string | Uint8Array) => {
    writes.push(String(chunk));
    return true;
  });
  try {
    await runAppReleaseCommand(["verify", "--commit", commit, "--contained-in", "main"], root, {});
  } finally {
    spy.mockRestore();
  }
  assert.equal(writes.join(""), "0.1.1\n");
});

test("build material records the verified DMG digest before any upload", async t => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "sdable-app-material-")));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const directory = join(root, "bundle");
  mkdirSync(directory);
  const content = Buffer.from("verified installer bytes");
  writeFileSync(join(directory, "Sdable_0.1.1_aarch64.dmg"), content);
  const output = join(root, "delivery-material.json");
  await runAppReleaseCommand([
    "material",
    "--version", "0.1.1",
    "--commit", commitA,
    "--run-url", "https://github.com/sdablehq/sdable/actions/runs/1",
    "--directory", directory,
    "--output", output,
  ], root, {});
  const material = JSON.parse(readFileSync(output, "utf8")) as Record<string, unknown>;
  assert.equal(material.version, "0.1.1");
  assert.equal(material.commit, commitA);
  assert.equal(material.assetName, "Sdable_0.1.1_aarch64.dmg");
  assert.equal(material.sha256, sha256Hex(content));
  assert.equal(material.dmg, "bundle/Sdable_0.1.1_aarch64.dmg");

  writeFileSync(join(directory, "Sdable_0.1.1_x86_64.dmg"), content);
  await assert.rejects(
    runAppReleaseCommand(["material", "--version", "0.1.1", "--commit", commitA, "--run-url", "https://example.test/run/2", "--directory", directory, "--output", output], root, {}),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "ambiguous_dmg",
  );
});

test("notarization accepts only an accepted submission with staple and Gatekeeper verification", async t => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), "sdable-app-notarize-")));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const image = join(root, "Sdable_0.1.1_aarch64.dmg");
  writeFileSync(image, "dmg");
  const calls: { command: string; args: readonly string[] }[] = [];
  const accepted: CommandRunner = (command, args): CommandOutput => {
    calls.push({ command, args });
    if (args[0] === "notarytool" && args[1] === "submit") {
      return { status: 0, stdout: JSON.stringify({ status: "Accepted", id: "sub-1" }), stderr: "" };
    }
    return { status: 0, stdout: "", stderr: "" };
  };
  const results = notarizeInstallerImages({ directory: root, credentials: { appleId: "id", password: "pw", teamId: "team" }, run: accepted });
  assert.deepEqual(results, [{ path: image, submissionId: "sub-1" }]);
  assert.deepEqual(calls.map(call => `${call.command} ${call.args[0] ?? ""} ${call.args[1] ?? ""}`), [
    "xcrun notarytool submit",
    "xcrun stapler staple",
    "xcrun stapler validate",
    "spctl --assess --type",
  ]);

  const rejectedCalls: { command: string; args: readonly string[] }[] = [];
  const rejected: CommandRunner = (command, args): CommandOutput => {
    rejectedCalls.push({ command, args });
    if (args[0] === "notarytool" && args[1] === "submit") {
      return { status: 0, stdout: JSON.stringify({ status: "Invalid", id: "sub-2" }), stderr: "" };
    }
    if (args[0] === "notarytool" && args[1] === "log") {
      return { status: 0, stdout: "rejection details", stderr: "" };
    }
    return { status: 0, stdout: "", stderr: "" };
  };
  let rejectedError: unknown;
  try {
    notarizeInstallerImages({ directory: root, credentials: { appleId: "id", password: "pw", teamId: "team" }, run: rejected });
  } catch (error) {
    rejectedError = error;
  }
  assert.ok(rejectedError instanceof ReleaseCandidateError);
  assert.equal(rejectedError.code, "notarization_rejected");
  assert.equal(rejectedError.data.log, "rejection details");
  assert.deepEqual(rejectedCalls.map(call => call.args[1]), ["submit", "log"]);

  const brokenStaple: CommandRunner = (_command, args): CommandOutput => {
    if (args[0] === "notarytool" && args[1] === "submit") {
      return { status: 0, stdout: JSON.stringify({ status: "Accepted", id: "sub-3" }), stderr: "" };
    }
    if (args[0] === "stapler" && args[1] === "validate") return { status: 1, stdout: "", stderr: "invalid" };
    return { status: 0, stdout: "", stderr: "" };
  };
  assert.throws(
    () => notarizeInstallerImages({ directory: root, credentials: { appleId: "id", password: "pw", teamId: "team" }, run: brokenStaple }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "staple_validate_failed",
  );

  assert.throws(
    () => notarizeInstallerImages({ directory: join(root, "missing"), credentials: { appleId: "id", password: "pw", teamId: "team" }, run: accepted }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "missing_dmg",
  );
  assert.throws(
    () => notarizationCredentials({ APPLE_ID: "id" }),
    (error: unknown) => error instanceof ReleaseCandidateError && error.code === "missing_credentials",
  );
});

interface ReleaseApiObservation {
  readonly method: string;
  readonly url: string;
  readonly authorization: string | undefined;
  readonly contentType: string | undefined;
  readonly body: Buffer;
}

async function releaseApi(content: Uint8Array, options: { readonly existing?: boolean } = {}): Promise<{
  readonly url: string;
  readonly observed: ReleaseApiObservation[];
  readonly close: () => void;
}> {
  const observed: ReleaseApiObservation[] = [];
  let created = options.existing === true;
  let uploaded = false;
  let port = 0;
  const asset = () => ({
    id: 9,
    name: "Sdable_0.1.1_aarch64.dmg",
    size: content.byteLength,
    state: "uploaded",
    digest: `sha256:${sha256Hex(content)}`,
  });
  const release = () => ({
    id: 7,
    tag_name: "v0.1.1",
    draft: true,
    target_commitish: commitA,
    html_url: "https://github.com/sdablehq/sdable/releases/7",
    assets: uploaded ? [asset()] : [],
  });
  const server = createServer(async (request: IncomingMessage, response: ServerResponse) => {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(Buffer.from(chunk));
    const body = Buffer.concat(chunks);
    const url = request.url ?? "";
    observed.push({
      method: request.method ?? "",
      url,
      authorization: request.headers.authorization,
      contentType: typeof request.headers["content-type"] === "string" ? request.headers["content-type"] : undefined,
      body,
    });
    const send = (status: number, value: unknown): void => {
      response.writeHead(status, { "content-type": "application/json" });
      response.end(JSON.stringify(value));
    };
    if (request.method === "GET" && url === "/repos/sdablehq/sdable/releases/tags/v0.1.1") {
      if (!created) {
        response.writeHead(404);
        response.end("{}");
        return;
      }
      send(200, release());
      return;
    }
    if (request.method === "GET" && url === "/repos/sdablehq/sdable/git/ref/tags/v0.1.1") {
      response.writeHead(404);
      response.end("{}");
      return;
    }
    if (request.method === "POST" && url === "/repos/sdablehq/sdable/releases") {
      created = true;
      send(201, release());
      return;
    }
    if (request.method === "POST" && url === "/repos/sdablehq/sdable/releases/7/assets?name=Sdable_0.1.1_aarch64.dmg") {
      uploaded = true;
      send(201, asset());
      return;
    }
    if (request.method === "GET" && url === "/repos/sdablehq/sdable/releases/7") {
      send(200, release());
      return;
    }
    if (request.method === "PATCH" && url === "/repos/sdablehq/sdable/releases/7") {
      send(200, release());
      return;
    }
    if (request.method === "GET" && url === "/repos/sdablehq/sdable/releases/assets/9") {
      response.writeHead(302, { location: `http://127.0.0.1:${port}/blob` });
      response.end();
      return;
    }
    if (request.method === "GET" && url === "/blob") {
      response.writeHead(200, { "content-type": "application/octet-stream" });
      response.end(content);
      return;
    }
    response.writeHead(500);
    response.end("unexpected");
  });
  await new Promise<void>(resolve => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  port = typeof address === "object" && address ? address.port : 0;
  return {
    url: `http://127.0.0.1:${port}`,
    observed,
    close: () => {
      server.close();
    },
  };
}

test("the GitHub adapter creates, uploads, redirects downloads and returns remote digests", async t => {
  const content = Buffer.from("verified installer bytes");
  const api = await releaseApi(content);
  t.onTestFinished(api.close);
  const gateway = createGitHubDraftGateway({
    owner: "sdablehq",
    repo: "sdable",
    token: "token",
    apiUrl: api.url,
    uploadUrl: api.url,
  });
  const result = await deliverAppDraft({
    version: "0.1.1",
    commit: commitA,
    assetName: "Sdable_0.1.1_aarch64.dmg",
    content,
    body: "draft body",
  }, gateway);
  assert.equal(result.status, "created");
  const create = api.observed.find(item => item.method === "POST" && item.url === "/repos/sdablehq/sdable/releases");
  assert.ok(create);
  assert.deepEqual(JSON.parse(create.body.toString()) as Record<string, unknown>, {
    tag_name: "v0.1.1",
    target_commitish: commitA,
    name: "Sdable 0.1.1",
    body: "draft body",
    draft: true,
  });
  const upload = api.observed.find(item => item.method === "POST" && item.url.includes("/assets?name="));
  assert.ok(upload);
  assert.equal(upload.contentType, "application/octet-stream");
  assert.deepEqual(upload.body, content);
  const blob = api.observed.find(item => item.url === "/blob");
  assert.ok(blob);
  assert.equal(blob.authorization, undefined);
});

test("the GitHub adapter completes an existing draft and refreshes its body", async t => {
  const content = Buffer.from("verified installer bytes");
  const api = await releaseApi(content, { existing: true });
  t.onTestFinished(api.close);
  const gateway = createGitHubDraftGateway({
    owner: "sdablehq",
    repo: "sdable",
    token: "token",
    apiUrl: api.url,
    uploadUrl: api.url,
  });
  const result = await deliverAppDraft({
    version: "0.1.1",
    commit: commitA,
    assetName: "Sdable_0.1.1_aarch64.dmg",
    content,
    body: "refreshed draft body",
  }, gateway);
  assert.equal(result.status, "completed");
  const update = api.observed.find(item => item.method === "PATCH" && item.url === "/repos/sdablehq/sdable/releases/7");
  assert.ok(update);
  assert.deepEqual(JSON.parse(update.body.toString()) as Record<string, unknown>, { body: "refreshed draft body" });
});

test("the delivery command builds the draft from the verified material and records its link", async t => {
  const { root, commit } = appRepository("0.1.1");
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const content = Buffer.from("verified installer bytes");
  const directory = join(root, "target", "release", "bundle", "dmg");
  mkdirSync(directory, { recursive: true });
  writeFileSync(join(directory, "Sdable_0.1.1_aarch64.dmg"), content);
  const materialPath = join(root, "release", "app-dmg", "delivery-material.json");
  await runAppReleaseCommand([
    "material",
    "--version", "0.1.1",
    "--commit", commit,
    "--run-url", "https://github.com/sdablehq/sdable/actions/runs/1",
    "--directory", directory,
    "--output", materialPath,
  ], root, {});
  const api = await releaseApi(content);
  t.onTestFinished(api.close);
  const summary = join(root, "summary.md");
  await runAppReleaseCommand(["deliver", "--material", materialPath], root, {
    GITHUB_REPOSITORY: "sdablehq/sdable",
    GH_TOKEN: "token",
    GITHUB_API_URL: api.url,
    SDABLE_RELEASE_UPLOAD_URL: api.url,
    GITHUB_STEP_SUMMARY: summary,
  });
  const create = api.observed.find(item => item.method === "POST" && item.url === "/repos/sdablehq/sdable/releases");
  assert.ok(create);
  const draft = JSON.parse(create.body.toString()) as Record<string, unknown>;
  assert.equal(draft.target_commitish, commit);
  assert.equal(draft.draft, true);
  assert.match(String(draft.body), /releases\/download\/v0\.1\.1\/Sdable_0\.1\.1_aarch64\.dmg/);
  assert.doesNotMatch(String(draft.body), /^## 0\.1\.1|actions\/runs\//m);
  assert.match(String(draft.body), /fixture change/);
  assert.match(String(draft.body), /Sdable_0\.1\.1_aarch64\.dmg/);
  assert.match(String(draft.body), new RegExp(sha256Hex(content)));
  const summaryText = readFileSync(summary, "utf8");
  assert.match(summaryText, /releases\/7/);
  assert.match(summaryText, /已新建草稿/);
});

test("draft delivery verifies the complete updater set and retries without uploading twice", async () => {
  const remote = fakeGateway();
  const input = {
    version: "0.2.3", commit: commitA, body: "release",
    assetName: "Sdable.dmg", content: Buffer.from("installer"),
    updates: ["Sdable.app.tar.gz", "Sdable.app.tar.gz.sig", "latest.json"].map(assetName =>
      ({ assetName, content: Buffer.from(assetName) })),
  };
  await deliverAppDraft(input, remote.gateway);
  await deliverAppDraft(input, remote.gateway);
  assert.equal(remote.uploads.length, 4);
  assert.equal(remote.downloads.length, 8);
  await assert.rejects(deliverAppDraft({ ...input, updates: [
    { assetName: "latest.json", content: Buffer.from("conflict") },
  ] }, remote.gateway));
  assert.equal(remote.uploads.length, 4);
});
