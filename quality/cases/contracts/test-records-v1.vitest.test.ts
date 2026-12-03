import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { expect, test } from "vitest";

import { loadCatalog } from "../../catalog/repository.ts";
import { publishStorage, readStorage } from "../../catalog/storage.ts";
import { repositoryRoot } from "../../config/test-paths.ts";
import { createRunStore } from "../../run-store.ts";
import { exportAllureResults, readReportEvents, readReportRun } from "../../reporters/allure-results.ts";

const temporaryRoot = (name: string) => mkdtempSync(path.join(tmpdir(), `sdable-${name}-`));
const manifestPath = (root: string) => path.join(root, "quality/catalog/definitions.json");

test("正式 v1 Catalog 从内容寻址清单读取，生产端与开发期同号配置在读取前拒绝", () => {
  const { catalog } = loadCatalog(repositoryRoot);
  expect(catalog.schemaVersion).toBe(1);

  const root = temporaryRoot("catalog-v1");
  publishStorage(root, catalog, "createNew");
  const manifest = readFileSync(manifestPath(root), "utf8");
  const reread = readStorage(root, manifest);
  expect(reread.schemaVersion).toBe(1);
  expect(reread.definitions.map(({ id }) => id)).toEqual(catalog.definitions.map(({ id }) => id));

  const developmentManifest = JSON.parse(manifest) as Record<string, unknown>;
  delete developmentManifest.schemaVersion;
  expect(() => readStorage(root, `${JSON.stringify(developmentManifest)}\n`)).toThrow("Unsupported Test Catalog storage");

  const rejected = temporaryRoot("catalog-old-version");
  expect(() => publishStorage(rejected, { ...catalog, schemaVersion: 3 } as unknown as typeof catalog, "createNew"))
    .toThrow("Invalid logical Catalog");
  expect(existsSync(manifestPath(rejected))).toBe(false);

  const development = temporaryRoot("catalog-dev-v1");
  mkdirSync(path.dirname(manifestPath(development)), { recursive: true });
  const developmentBytes = `${JSON.stringify({ schemaVersion: 1, definitions: [{ id: "legacy", gates: ["legacy"] }] }, null, 2)}\n`;
  writeFileSync(manifestPath(development), developmentBytes);
  expect(() => readStorage(development, developmentBytes)).toThrow("Unsupported Test Catalog storage");
  expect(readFileSync(manifestPath(development), "utf8")).toBe(developmentBytes);
});

test("正式 v1 Run 从同一事件与摘要重建一致报告，开发期同号与旧记录按过期保留", () => {
  const { catalog } = loadCatalog(repositoryRoot);
  const definition = catalog.definitions.find(({ id }) => id === "release-framework")!;
  expect(definition.steps).toHaveLength(1);
  const root = temporaryRoot("run-v1");
  const verificationBasis = { specSetDigest: "spec", coverageDigest: "coverage", catalogDigest: "catalog", planDigest: "plan" };
  const store = createRunStore({ planId: "fast", revision: "test-revision", verificationBasis, definitions: [definition], root });
  store.summary.total = 1;
  store.summary.completed = 1;
  store.event("run.started", { planId: "fast", total: 1, verificationBasis, revision: "test-revision" });
  store.event("definition.started", { definitionId: definition.id });
  store.event("step.started", { definitionId: definition.id, stepIndex: 0, command: definition.steps[0]!.command });
  store.appendOutput("stdout", definition.id, 0, "ok\n");
  store.appendOutput("stderr", definition.id, 0, "");
  store.event("step.finished", { definitionId: definition.id, stepIndex: 0, status: "passed", exitCode: 0 });
  store.event("definition.finished", { definitionId: definition.id, status: "passed" });
  store.summary.results.push({ definitionId: definition.id, status: "passed", durationMs: 1 });
  store.finish("passed");

  expect(store.summary.schemaVersion).toBe(1);
  const run = readReportRun(store.directory);
  expect(run.schemaVersion).toBe(1);
  expect(readReportEvents(store.directory, store.runId, [], run.schemaVersion)).toHaveLength(6);
  const first = exportAllureResults(store.directory, path.join(root, "report-a"));
  const second = exportAllureResults(store.directory, path.join(root, "report-b"));
  expect(first.results.map(({ uuid, status }) => [uuid, status])).toEqual(second.results.map(({ uuid, status }) => [uuid, status]));
  expect(first.results[0]?.status).toBe("passed");

  const runs = path.join(root, ".test-results", "runs");
  const developmentDirectory = path.join(runs, "development-v1");
  mkdirSync(developmentDirectory, { recursive: true });
  const developmentSummary = { schemaVersion: 1, runId: "development-v1", planId: "fast", revision: "old",
    workingTreeDirty: false, platform: "darwin-arm64", startedAt: new Date().toISOString(), endedAt: new Date().toISOString(),
    outcome: "passed", completed: 0, total: 0, limitations: [], results: [] };
  const developmentFile = path.join(developmentDirectory, "summary.json");
  writeFileSync(developmentFile, `${JSON.stringify(developmentSummary)}\n`);
  const developmentBytes = readFileSync(developmentFile, "utf8");
  expect(() => readReportRun(developmentDirectory)).toThrow("开发期记录已过期");
  expect(readFileSync(developmentFile, "utf8")).toBe(developmentBytes);

  const legacyDirectory = path.join(runs, "legacy-v4");
  mkdirSync(legacyDirectory, { recursive: true });
  const legacyFile = path.join(legacyDirectory, "summary.json");
  writeFileSync(legacyFile, `${JSON.stringify({ ...developmentSummary, runId: "legacy-v4", schemaVersion: 4, verificationBasis, definitions: [definition] })}\n`);
  const legacyBytes = readFileSync(legacyFile, "utf8");
  expect(() => readReportRun(legacyDirectory)).toThrow("不是正式 v1");
  expect(readFileSync(legacyFile, "utf8")).toBe(legacyBytes);

  const limitations: string[] = [];
  expect(readReportEvents(legacyDirectory, "legacy-v4", limitations, 4)).toEqual([]);
  expect(limitations).toEqual(["开发期运行事件已过期；不读取为正式 v1 证据"]);
});
