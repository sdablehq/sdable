import assert from "node:assert/strict";
import { test } from "vitest";
import {
  candidateBranch,
  compareVersions,
  isDeferredProduct,
  openProductIds,
  planReleaseCandidate,
  resolveReleaseBaseline,
  suggestedVersion,
  type ReleasePleaseCandidate,
} from "../../../tooling/build/src/release/candidate.ts";
import { renderCandidateBody } from "../../../tooling/build/src/release/candidate-body.ts";
import { extractChangelogSection, prependChangelogSection } from "../../../tooling/build/src/release/changelog.ts";
import type { ReleaseFramework, ReleaseProduct } from "../../../tooling/build/src/release/framework.ts";

function product(id: string, root: string, version = "0.1.0"): ReleaseProduct {
  return { id, root, version, manifest: { name: `@sdable/${id}` }, nativeTargets: [], resources: [] };
}
function framework(): ReleaseFramework {
  return {
    root: "/fixture",
    config: {
      "separate-pull-requests": true,
      packages: { "apps/desktop": { component: "app", "release-type": "simple", "initial-version": "0.1.0" } },
    },
    packages: new Map(),
    products: new Map([["app", product("app", "apps/desktop")]]),
    native: new Map(),
  };
}

test("a reachable released tag becomes the product baseline", () => {
  const baseline = resolveReleaseBaseline({
    product: product("app", "apps/desktop"),
    tags: [{ name: "v0.1.0", sha: "a".repeat(40) }, { name: "v0.2.0", sha: "b".repeat(40) }, { name: "connector-catalog-v9.9.9", sha: "c".repeat(40) }],
    rootCommit: "f".repeat(40),
  });
  assert.equal(baseline.kind, "released");
  assert.equal(baseline.tag, "v0.2.0");
  assert.equal(baseline.version, "0.2.0");
  assert.equal(baseline.includeStart, undefined);
});

test("recorded release history without a locatable tag is reported", () => {
  const baseline = resolveReleaseBaseline({
    product: product("connector-catalog", "connectors/catalog", "0.1.2"),
    tags: [],
    manifestVersion: "0.1.2",
    rootCommit: "f".repeat(40),
  });
  assert.equal(baseline.kind, "missing");
  assert.match(baseline.label, /connector-catalog-v0\.1\.2/);
  const plan = planReleaseCandidate({ trigger: "manual", product: product("connector-catalog", "connectors/catalog", "0.1.2"), baseline, commits: 3, existingCandidate: false });
  assert.equal(plan.action, "blocked");
});

test("a merged version without its tag reports the missing baseline instead of reusing an older tag", () => {
  const baseline = resolveReleaseBaseline({
    product: product("app", "apps/desktop", "0.2.0"),
    tags: [{ name: "v0.1.0", sha: "a".repeat(40) }],
    manifestVersion: "0.2.0",
    rootCommit: "f".repeat(40),
  });
  assert.equal(baseline.kind, "missing");
  assert.match(baseline.label, /v0\.2\.0/);
});

test("a recorded version already present at the audited source start is a released baseline", () => {
  const releasedAtStart = resolveReleaseBaseline({
    product: product("connector-catalog", "connectors/catalog", "0.1.2"),
    tags: [],
    manifestVersion: "0.1.2",
    sourceStartVersion: "0.1.2",
    rootCommit: "e".repeat(40),
  });
  assert.equal(releasedAtStart.kind, "released");
  assert.equal(releasedAtStart.version, "0.1.2");
  assert.equal(releasedAtStart.rpBase, "e".repeat(40));
  assert.equal(releasedAtStart.includeStart, undefined);
  assert.match(releasedAtStart.label, /起始提交.*0\.1\.2/);
  const mismatched = resolveReleaseBaseline({
    product: product("connector-catalog", "connectors/catalog", "0.1.2"),
    tags: [],
    manifestVersion: "0.1.2",
    sourceStartVersion: "0.1.0",
    rootCommit: "e".repeat(40),
  });
  assert.equal(mismatched.kind, "missing");
});

test("a product without release history starts at the audited source commit", () => {
  const baseline = resolveReleaseBaseline({
    product: product("app", "apps/desktop"),
    tags: [],
    rootCommit: "e".repeat(40),
  });
  assert.equal(baseline.kind, "initial");
  assert.equal(baseline.includeStart, true);
  assert.equal(baseline.sha, "e".repeat(40));
  assert.match(baseline.label, /起始提交/);
});

test("automatic runs only create a candidate when Release Please finds product changes", () => {
  const releasePlease: ReleasePleaseCandidate = { version: "0.1.1", updates: [] };
  assert.equal(planReleaseCandidate({
    trigger: "push", product: product("app", "apps/desktop"), baseline: { product: "app", kind: "released", sha: "a", version: "0.1.0", label: "v0.1.0" },
    commits: 2, existingCandidate: false, releasePlease,
  }).action, "create");
  assert.equal(planReleaseCandidate({
    trigger: "push", product: product("app", "apps/desktop"), baseline: { product: "app", kind: "released", sha: "a", version: "0.1.0", label: "v0.1.0" },
    commits: 2, existingCandidate: false,
  }).action, "none");
  assert.equal(planReleaseCandidate({
    trigger: "push", product: product("app", "apps/desktop"), baseline: { product: "app", kind: "released", sha: "a", version: "0.1.0", label: "v0.1.0" },
    commits: 1, existingCandidate: true,
  }).action, "refresh");
});

test("manual preparation reuses a candidate, backfills shared changes, or reports no commits", () => {
  const app = product("app", "apps/desktop");
  const baseline = { product: "app", kind: "released" as const, sha: "a", version: "0.1.0", label: "v0.1.0" };
  assert.equal(planReleaseCandidate({ trigger: "manual", product: app, baseline, commits: 4, existingCandidate: true }).action, "reuse");
  const backfill = planReleaseCandidate({ trigger: "manual", product: app, baseline, commits: 4, existingCandidate: false });
  assert.equal(backfill.action, "backfill");
  assert.equal(planReleaseCandidate({ trigger: "manual", product: app, baseline, commits: 0, existingCandidate: false }).action, "empty");
});

test("the suggested backfill version advances a released product by one patch", () => {
  assert.equal(suggestedVersion({ product: "app", kind: "released", sha: "a", version: "0.1.0", label: "v0.1.0" }, framework(), product("app", "apps/desktop")), "0.1.1");
  assert.equal(suggestedVersion({ product: "app", kind: "initial", label: "start" }, framework(), product("app", "apps/desktop")), "0.1.0");
  assert.equal(compareVersions("0.2.0", "0.1.9"), 1);
  assert.equal(compareVersions("1.0.0-rc.1", "1.0.0"), -1);
});

test("only the first-release products are open and previews remain deferred", () => {
  assert.deepEqual(openProductIds(), ["app", "connector-catalog"]);
  assert.equal(isDeferredProduct("preview-web"), true);
  assert.equal(isDeferredProduct("preview-tauri"), true);
  assert.equal(isDeferredProduct("app"), false);
  assert.equal(candidateBranch("app"), "release-candidate--app");
});

test("the released candidate body exposes the full repository range and changelog section", () => {
  const body = renderCandidateBody({
    product: "app",
    repository: { owner: "sdablehq", repo: "sdable" },
    baseline: { product: "app", kind: "released", sha: "a".repeat(40), version: "0.1.0", tag: "v0.1.0", label: "v0.1.0（aaaaaaaaaaaa）" },
    targetSha: "b".repeat(40),
    targetBranch: "main",
    version: "0.1.1",
    action: "refresh",
    reason: "刷新已有候选",
    pendingCommits: ["feat(app): add release candidate"],
    refreshedCommits: ["fix(shared): repair release tooling"],
    changelogSection: "## 0.1.1\n\n- 交付发布候选",
    verification: { ok: true, failures: [] },
    manualPaths: ["apps/desktop/CHANGELOG.md"],
  });
  assert.match(body, /https:\/\/github\.com\/sdablehq\/sdable\/compare\/v0\.1\.0\.\.\.bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb/);
  assert.match(body, /`0\.1\.1`/);
  assert.match(body, /## 交付说明/);
  assert.match(body, /## 上次自动刷新后新增/);
  assert.match(body, /## 保留的人工修订/);
});

test("the first-release candidate body points at the audited start commit", () => {
  const body = renderCandidateBody({
    product: "app",
    repository: { owner: "sdablehq", repo: "sdable" },
    baseline: { product: "app", kind: "initial", sha: "c".repeat(40), label: "公开源码起始提交 cccccccccccc（含）", includeStart: true },
    targetSha: "d".repeat(40),
    targetBranch: "main",
    version: "0.1.0",
    action: "backfill",
    reason: "仅有目录外共享改动，补建候选",
    pendingCommits: ["chore: initial public source"],
    refreshedCommits: [],
    changelogSection: "## 0.1.0\n\n- 首版",
    verification: { ok: true, failures: [] },
    manualPaths: [],
  });
  assert.match(body, /起始提交/);
  assert.match(body, /compare\/cccccccccccccccccccccccccccccccccccccccc\.\.\.dddddddddddddddddddddddddddddddddddddddd/);
});

test("changelog helpers preserve manual notes and are idempotent", () => {
  const content = "# App changelog\n\n## 0.1.0\n\n- earlier\n";
  const updated = prependChangelogSection(content, "0.1.1", ["feat(app): candidate"]);
  assert.match(updated, /## 0\.1\.1/);
  assert.match(updated, /- feat\(app\): candidate/);
  assert.equal(prependChangelogSection(updated, "0.1.1", ["ignored"]), updated);
  assert.equal(extractChangelogSection(updated, "0.1.1"), "## 0.1.1\n\n### 待审提交\n\n- feat(app): candidate");
  assert.equal(extractChangelogSection(updated, "9.9.9"), undefined);
});
