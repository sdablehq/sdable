import assert from "node:assert/strict";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { afterEach, test } from "vitest";
import { inspectProviderOwnership } from "../../checks/provider-ownership.ts";

const roots: string[] = [];

afterEach(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function fixture(files: Record<string, string>): string {
  const root = mkdtempSync(path.join(tmpdir(), "provider-ownership-"));
  roots.push(root);
  writeFileSync(
    path.join(mkdir(path.join(root, "connectors/catalog")), "catalog.json"),
    JSON.stringify({ schemaVersion: 1, connectors: [{ adapter: "codex" }, { adapter: "claude" }] }),
  );
  for (const [file, source] of Object.entries(files)) {
    const absolute = path.join(root, file);
    mkdirSync(path.dirname(absolute), { recursive: true });
    writeFileSync(absolute, source);
  }
  return root;
}

function mkdir(directory: string): string {
  mkdirSync(directory, { recursive: true });
  return directory;
}

const RUST = "apps/desktop/host/src/agent_runtime";
const PROVIDERS = `${RUST}/providers`;

test("the current repository keeps provider-private implementations inside their adapters", () => {
  assert.deepEqual(inspectProviderOwnership(process.cwd()).issues, []);
});

test("the provider boundary inspects the selected checkout, including uncommitted files", () => {
  const source = "use super::providers::codex::helper;\n";
  const root = fixture({
    [`.worktrees/old/${RUST}/common.rs`]: source,
    [`.test-results/frozen/${RUST}/common.rs`]: source,
    [`${RUST}/added.rs`]: source,
  });
  const issues = inspectProviderOwnership(root).issues;
  assert.equal(issues.length, 1);
  assert.match(issues[0]!, /added\.rs/);
});

test("assembly entries may select adapters and shared protocol modules remain reusable", () => {
  const root = fixture({
    [`${PROVIDERS}/mod.rs`]: "mod codex;\nmod claude;\nuse codex::CODEX;\nuse claude::CLAUDE;\n",
    [`${PROVIDERS}/codex.rs`]: "use super::super::acp_contract::SharedProviderExtensions;\n",
    [`${PROVIDERS}/claude.rs`]: "use super::super::acp_contract::SharedProviderExtensions;\n",
    [`${RUST}.rs`]: "#[cfg(test)]\nuse providers::{codex_acp_launch_config};\nuse providers::{AcpProviderId, ProviderLocalHooks, provider_definition};\n",
    "apps/desktop/sidecars/acp/wire.ts": "export type Wire = Record<string, unknown>;\n",
    "apps/desktop/sidecars/acp/sdable-acp-bridge.ts":
      'import * as codex from "./codex-steering.ts";\nimport type { Wire } from "./wire.ts";\nexport { codex };\n',
    "apps/desktop/sidecars/acp/codex-steering.ts":
      'import type { Wire } from "./wire.ts";\nexport function eligible(value: Wire): boolean { return true; }\n',
  });
  assert.deepEqual(inspectProviderOwnership(root).issues, []);
});

test("a common module cannot import a provider-private implementation or re-export it", () => {
  const root = fixture({
    [`${RUST}/steering.rs`]: "use super::providers::codex_steering::deliver;\n",
    [`${RUST}/session.rs`]: "use providers::{codex_acp_launch_config};\n",
    "apps/desktop/sidecars/acp/shared.ts": 'export { eligible } from "./codex-steering.ts";\n',
    "apps/desktop/sidecars/acp/codex-steering.ts": "export function eligible(): boolean { return true; }\n",
  });
  const issues = inspectProviderOwnership(root).issues;
  assert.ok(issues.some(issue => issue.includes("common module imports provider-private codex_steering")));
  assert.ok(issues.some(issue => issue.includes("provider-private codex_acp_launch_config")));
  assert.ok(issues.some(issue => issue.includes("common module imports codex private implementation")));
});

test("one adapter cannot reach into another adapter's private implementation", () => {
  const root = fixture({
    [`${PROVIDERS}/codex_steering.rs`]: "pub(super) fn deliver() {}\n",
    [`${PROVIDERS}/claude_steering.rs`]: "use super::codex_steering::deliver;\n",
    "apps/desktop/sidecars/acp/codex-steering.ts": "export const boundary = \"postModelRequest\";\n",
    "apps/desktop/sidecars/acp/claude-steering.ts":
      'import { boundary } from "./codex-steering.ts";\nexport const claude = boundary;\n',
  });
  const issues = inspectProviderOwnership(root).issues;
  assert.ok(issues.some(issue => issue.includes("claude adapter imports codex private implementation")));
  assert.ok(issues.some(issue => issue.includes("claude adapter imports codex private implementation apps/desktop/sidecars/acp/codex-steering.ts")));
});
