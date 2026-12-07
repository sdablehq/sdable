import { required } from "../../fixtures/assertions.ts";
import { test } from "vitest";
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { validateCompatibilityManifest } from "@sdable/build-tools/storage-compatibility";
import { verifyApplicationStorage } from "../../../tooling/build/src/storage-distribution.ts";
import { stageWebService } from "../../../previews/web/scripts/composition.ts";

test("staged Web Bundle declares its observation storage without the retired import executor", { timeout: 30_000 }, async t => {
  const root = mkdtempSync(join(tmpdir(), "sdable-web-storage-"));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  await stageWebService(root);
  const service = join(root, "service-bundle");
  assert.deepEqual(JSON.parse(readFileSync(join(service, "protocol.json"), "utf8")), {
    protocolVersion: 1, resourceProtocolVersion: 1,
  });
  const manifest = validateCompatibilityManifest(
    JSON.parse(readFileSync(join(service, "storage-compatibility.json"), "utf8")), null,
  );
  assert(manifest.formats.some(format =>
    format.kind === "runtime.service-observation" && format.scope === "runtime.instanceKey"));
  for (const retired of ["storage-maintenance.mjs", "storage-receipts.mjs", "storage-legacy-v0.mjs"]) {
    assert.equal(existsSync(join(service, retired)), false, retired);
  }
});

test("application package gate isolates runtime commitments and rejects altered published steps", { timeout: 30_000 }, t => {
  const root = mkdtempSync(join(tmpdir(), "sdable-storage-distribution-"));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  const lockPath = join(root, "baseline.json");
  const format = {
    kind: "app.fixture", scope: "application", currentDataVersion: 1,
    supportedSources: ["raw"], steps: [{ id: "fixture.raw-to-1", from: "raw", to: 1, checksum: "a".repeat(64) }],
    sourceFixture: "fixture.json",
    fixtureProvenance: "sanitized source",
  };
  writeFileSync(lockPath, JSON.stringify({ manifestVersion: 1, formats: [format], absorbedFormats: [{kind:"runtime.object",scope:"runtime.root",historicalCurrentDataVersion:1,supportedSources:[1],historicalSteps:[],databaseKind:"runtime.database",databaseSources:[1]}] }));
  const executable = join(root, "manifest-exporter");
  const exportManifest = (data: unknown) => writeFileSync(executable,
    "#!" + process.execPath + "\nif(process.argv[2]!=='--sdable-storage-manifest') process.exit(9);\nprocess.stdout.write(" + JSON.stringify(JSON.stringify(data)) + ");\n",
    { mode: 0o755 });
  const app = { manifestVersion: 1, application: [format], core: { manifestVersion: 1, formats: [] } };
  exportManifest(app);
  assert.equal(verifyApplicationStorage(executable, { lockPath }).formats.length, 1);
  required(required(app.application[0]).steps[0]).checksum = "b".repeat(64);
  exportManifest(app);
  assert.equal(verifyApplicationStorage(executable, { lockPath }).formats.length, 1);
  required(required(app.application[0]).steps[0]).id = "fixture.changed-contract";
  exportManifest(app);
  assert.throws(() => verifyApplicationStorage(executable, { lockPath }), /Published migration changed/);
});
