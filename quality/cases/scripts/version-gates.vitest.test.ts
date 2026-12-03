import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test, type TestContext } from "vitest";
import { checkSpecVersionFree } from "../../check-spec-version-free.ts";
import { exportPublicSource, PublicSourceExportError } from "../../../scripts/export-public-source.ts";

function createTree(context: TestContext, files: Record<string, string>) {
  const root = mkdtempSync(join(tmpdir(), "sdable-version-gates-"));
  context.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  for (const [file, content] of Object.entries(files)) {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), content);
  }
  execFileSync("git", ["init", "-q"], { cwd: root });
  execFileSync("git", ["add", "-A"], { cwd: root });
  return root;
}

test("Current Spec version patterns fail unless an exact protocol allowlist entry exists", (context) => {
  const file = "openspec/specs/agent-collaboration/provider-protocol/spec.md";
  const content = "OpenCode 返回 v2\n";
  const root = createTree(context, { [file]: content });
  assert.equal(checkSpecVersionFree(root).ok, true);

  writeFileSync(join(root, file), `${content}迁移 39→40\n`);
  const arrow = checkSpecVersionFree(root);
  assert.equal(arrow.ok, false);
  assert.ok(arrow.failures.some(failure => failure.message.includes("migration-arrow")));
});

test("export refuses a tree whose gate fails and writes nothing", (context) => {
  const file = "openspec/specs/demo/spec.md";
  const content = "export const config = { schemaVersion: 1 };\n";
  const root = createTree(context, {
    [file]: content,
  });
  const destination = join(root, "exported");
  assert.throws(
    () => exportPublicSource(root, { destination }),
    error => error instanceof PublicSourceExportError
      && error.failures.some(failure => failure.message.includes(file)),
  );
  assert.equal(existsSync(destination), false);
});

test("export strips internal material", (context) => {
  const internal = "openspec/changes/archive/old.md";
  const internalContent = "旧版本 v2\n";
  const visible = "openspec/specs/demo/spec.md";
  const root = createTree(context, {
    [internal]: internalContent,
    [visible]: "# Current Spec\n",
    "release/storage-compatibility-lock.json": "{}\n",
  });
  const destination = join(root, "exported");
  const result = exportPublicSource(root, { destination });
  assert.match(result.tree, /^[a-f0-9]{40}$/u);
  assert.equal(existsSync(join(destination, visible)), true);
  assert.equal(existsSync(join(destination, internal)), false);
});
