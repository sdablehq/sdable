import assert from "node:assert/strict";
import { mkdtemp, mkdir, readFile, rm, stat, symlink, utimes, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { test } from "vitest";
import { withBuildOwner } from "../../../tooling/build/src/build-cache.ts";
import { publishNoticeTree } from "../../../tooling/build/src/stage-third-party-notices.ts";

async function noticeStage(root: string, name: string, text: string, missing = [] as object[]) {
  const stage = path.join(root, name);
  await mkdir(path.join(stage, "npm", "example@1.0.0"), { recursive: true });
  await writeFile(path.join(stage, "npm", "example@1.0.0", "LICENSE"), text);
  await writeFile(path.join(stage, "index.json"), `${JSON.stringify({
    schemaVersion: 1,
    scope: "Conservative dependency inventory; not proof of release approval",
    runtimeGaps: [],
    packages: [{ kind: "npm", name: "example", version: "1.0.0", license: "MIT", texts: ["npm/example@1.0.0/LICENSE"], sources: [] }],
    missing,
  }, null, 2)}\n`);
  return stage;
}

test("notice publication keeps unchanged timestamps, removes old entries and retries strict gaps", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-notices-"));
  const output = path.join(root, "notices");
  try {
    const incomplete = await noticeStage(root, "incomplete", "first", [{ kind: "npm", name: "missing", version: "1" }]);
    const first = await withBuildOwner(`${output}.stage`, () => publishNoticeTree(incomplete, output, { strict: true }));
    assert.equal(first.strictFailed, true);
    assert.equal(first.missingTexts, 1);
    await writeFile(path.join(output, "index.json.lock"), "old index lease sidecar");
    await mkdir(path.join(output, "npm", "retired@1.0.0"));
    await writeFile(path.join(output, "npm", "retired@1.0.0", "LICENSE"), "obsolete");

    const complete = await noticeStage(root, "complete", "first");
    const second = await withBuildOwner(`${output}.stage`, () => publishNoticeTree(complete, output, { strict: true }));
    assert.equal(second.strictFailed, false);
    await assert.rejects(stat(path.join(output, "index.json.lock")), { code: "ENOENT" });
    await assert.rejects(stat(path.join(output, "npm", "retired@1.0.0")), { code: "ENOENT" });
    assert.deepEqual(JSON.parse(await readFile(path.join(output, "index.json"), "utf8")).missing, []);

    const fixed = new Date("2020-01-01T00:00:00.000Z");
    const license = path.join(output, "npm", "example@1.0.0", "LICENSE");
    await utimes(license, fixed, fixed);
    await utimes(path.join(output, "index.json"), fixed, fixed);
    await utimes(output, fixed, fixed);
    await withBuildOwner(`${output}.stage`, () => publishNoticeTree(complete, output, { strict: true }));
    assert.equal((await stat(license)).mtimeMs, fixed.getTime());
    assert.equal((await stat(path.join(output, "index.json"))).mtimeMs, fixed.getTime());
    assert.equal((await stat(output)).mtimeMs, fixed.getTime());

    const changed = await noticeStage(root, "changed", "changed license");
    await withBuildOwner(`${output}.stage`, () => publishNoticeTree(changed, output, { strict: true }));
    assert.equal(await readFile(license, "utf8"), "changed license");
  } finally { await rm(root, { recursive: true, force: true }); }
});

test("notice publication refuses unowned or damaged output and can retry after repair", { timeout: 30_000 }, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), "sdable-notices-"));
  const output = path.join(root, "notices");
  try {
    const stage = await noticeStage(root, "stage", "license");
    await mkdir(output);
    await writeFile(path.join(output, "personal.txt"), "do not remove");
    await assert.rejects(publishNoticeTree(stage, output), /non-inventory output directory/);
    assert.equal(await readFile(path.join(output, "personal.txt"), "utf8"), "do not remove");
    await rm(path.join(output, "personal.txt"));
    await publishNoticeTree(stage, output);
    await symlink("index.json", path.join(output, "linked"));
    await assert.rejects(publishNoticeTree(stage, output), /non-regular entry/);
    await rm(path.join(output, "linked"));
    assert.equal((await publishNoticeTree(stage, output)).strictFailed, false);
  } finally { await rm(root, { recursive: true, force: true }); }
});
