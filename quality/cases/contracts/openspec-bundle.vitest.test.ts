import { requirementMarkdown } from "../../fixtures/data/requirement-markdown.ts";
import { expect, inject, test } from "vitest";
import { repositoryRoot as repoRoot } from "../../config/test-paths.ts";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import {
  inspectManagedOpenSpecRuntime,
  productDescriptorEnv,
  resolveOpenSpecMaterialRoot,
} from "../../material-inputs/runtime-material.ts";
import { inspectProjectedCurrentSpecs } from "../../openspec-projection.ts";
import { inspectPackagedSdableGovernance, sdableSchemaName } from "../../../tooling/build/src/openspec-governance.ts";

const cli = inject("openspecCli");

const run = (cwd: string, args: string[]) => {
  const result = spawnSync(process.execPath, [cli, ...args], {
    cwd,
    encoding: "utf8",
  });
  if (result.error) throw result.error;
  return result;
};

test("frozen execution requires an OpenSpec material descriptor", () => {
  expect(() =>
    resolveOpenSpecMaterialRoot(repoRoot, {
      SDABLE_TEST_FROZEN_SOURCE: repoRoot,
    }),
  ).toThrow("Frozen execution requires openspec-runtime material descriptor");
});

test("frozen execution resolves relative material paths from its frozen root", () => {
  const frozen = fs.mkdtempSync(path.join(os.tmpdir(), "sdable-openspec-frozen-"));
  try {
    const runtime = path.join(frozen, "inputs/openspec");
    fs.mkdirSync(runtime, { recursive: true });
    fs.writeFileSync(
      path.join(frozen, "openspec-runtime.json"),
      JSON.stringify({ paths: { openspec: "inputs/openspec" } }),
    );
    const environment = {
      SDABLE_TEST_FROZEN_SOURCE: frozen,
      [productDescriptorEnv]: JSON.stringify({
        "openspec-runtime": "openspec-runtime.json",
      }),
    };
    expect(resolveOpenSpecMaterialRoot(repoRoot, environment)).toBe(runtime);
  } finally {
    fs.rmSync(frozen, { recursive: true, force: true });
  }
});

test("quality projection rejects a schema path cycle", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "sdable-openspec-cycle-"));
  try {
    const spec = path.join(root, "openspec/specs/demo/spec.md");
    fs.mkdirSync(path.dirname(spec), { recursive: true });
    fs.writeFileSync(
      spec,
      "# Demo\n\n### Requirement: Work\nThe system SHALL work.\n\n#### Scenario: Used\n- **WHEN** used\n- **THEN** works\n",
    );
    fs.symlinkSync("schemas", path.join(root, "openspec/schemas"));
    expect(() => inspectProjectedCurrentSpecs(root)).toThrow(/ELOOP|cycle/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("managed runtime manifest identity uses the shared integrity and digest contract", () => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "sdable-openspec-manifest-"));
  try {
    const manifest = {
      package: "@fission-ai/openspec",
      version: "2.1.1",
      node: ">=22.20.0",
      workflowProfile: "core",
      integrity: "sha512-x",
      cliEntry: "openspec/package/bin/openspec.js",
      cliDigest: `sha256:${"0".repeat(64)}`,
      packageDigest: `sha256:${"0".repeat(64)}`,
      runtimeTreeDigest: `sha256:${"0".repeat(64)}`,
    };
    fs.writeFileSync(path.join(directory, "openspec-bundle.json"), JSON.stringify(manifest));
    expect(() => inspectManagedOpenSpecRuntime(directory)).toThrow(
      "Unexpected managed OpenSpec runtime",
    );
    manifest.integrity = `sha512-${"a".repeat(32)}`;
    for (const requirement of [
      ">= 22.20.0",
      ">=+22.20.0",
      ">=022.20.0",
      ">=9007199254740992.0.0",
      "\uFEFF>=22.20.0",
      "\u0085>=22.20.0",
    ]) {
      manifest.node = requirement;
      fs.writeFileSync(path.join(directory, "openspec-bundle.json"), JSON.stringify(manifest));
      expect(() => inspectManagedOpenSpecRuntime(directory)).toThrow(
        "Unsupported Node requirement",
      );
    }
    manifest.node = ">=22.20.0";
    fs.mkdirSync(path.join(directory, "package"));
    fs.mkdirSync(path.join(directory, "node_modules/@fission-ai"), { recursive: true });
    const flatPackage = path.join(directory, "node_modules/@fission-ai/openspec");
    fs.symlinkSync("missing-flat-package", flatPackage);
    fs.writeFileSync(path.join(directory, "openspec-bundle.json"), JSON.stringify(manifest));
    expect(() => inspectManagedOpenSpecRuntime(directory)).toThrow(
      "sibling flat package",
    );
    fs.unlinkSync(flatPackage);
    fs.symlinkSync("missing-bin-target", path.join(directory, "node_modules/.bin"));
    expect(() => inspectManagedOpenSpecRuntime(directory)).toThrow(
      "package-manager bin links",
    );
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});

test("packaged Sdable governance contains only the formal v1 identity", () => {
  const schemas = path.resolve(path.dirname(cli), "../schemas");
  const identity = inspectPackagedSdableGovernance(schemas);
  expect(identity.schemaName).toBe(sdableSchemaName);
  expect(identity.schemaVersion).toBe(1);
  expect(identity.modelName).toBe("sdable-governance-model");
  expect(identity.modelVersion).toBe(1);

  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "sdable-openspec-governance-"));
  try {
    const schema = path.join(directory, sdableSchemaName);
    fs.cpSync(path.join(schemas, sdableSchemaName), schema, { recursive: true });
    expect(inspectPackagedSdableGovernance(directory)).toEqual(identity);

    const retired = path.join(directory, "sdable-schema-v3");
    fs.mkdirSync(retired);
    expect(() => inspectPackagedSdableGovernance(directory)).toThrow("retired Sdable schema");
    fs.rmdirSync(retired);

    fs.appendFileSync(path.join(schema, "templates/proposal.md"), "\nDifferent v1 template.\n");
    expect(() => inspectPackagedSdableGovernance(directory)).toThrow("differs from the formal governance assets");
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
});

test("packaged OpenSpec preserves Change creation, validation and worktree boundaries", () => {
const version = run(repoRoot, ["--version"]).stdout.trim();
const runtimeRoot = path.dirname(path.dirname(path.dirname(cli)));
const identity = inspectManagedOpenSpecRuntime(runtimeRoot);
if (fs.existsSync(path.join(runtimeRoot, "node_modules/@fission-ai/openspec")) ||
    fs.existsSync(path.join(runtimeRoot, "node_modules/.bin"))) {
  throw new Error("staged OpenSpec runtime retains a flat package or package-manager bin links");
}
if (version !== identity.version) {
  throw new Error(`staged OpenSpec CLI is ${version || "unknown"}; expected ${identity.version}`);
}

const tempRoot = fs.mkdtempSync(path.join(os.tmpdir(), "sdable-openspec-check-"));
try {
  const init = run(tempRoot, ["init", "--tools", "none", "--language", "Chinese", "--no-animation"]);
  if (init.status !== 0) throw new Error(init.stderr || "OpenSpec init failed");
  const config = fs.readFileSync(path.join(tempRoot, "openspec", "config.yaml"), "utf8");
  if (!config.includes("Language: Chinese") || !config.includes("Keep OpenSpec structural headings and SHALL/MUST keywords in English.")) {
    throw new Error("OpenSpec Chinese init did not preserve the official language context");
  }

  const change = run(tempRoot, [
    "new",
    "change",
    "sdable-boundary-check",
    "--description",
    "Check the controlled Change boundary",
    "--goal",
    "Confirm the official CLI creates only the Change shell",
    "--schema",
    "spec-driven",
    "--json",
  ]);
  if (change.status !== 0) throw new Error(change.stderr || "OpenSpec new change failed");

  const changeRoot = path.join(tempRoot, "openspec", "changes", "sdable-boundary-check");
  const files = fs.readdirSync(changeRoot).sort();
  if (files.join(",") !== ".openspec.yaml,README.md") {
    throw new Error(`unexpected generated Change files: ${files.join(",")}`);
  }

  const validation = run(tempRoot, ["validate", "sdable-boundary-check", "--json"]);
  const envelope = JSON.parse(validation.stdout);
  const item = envelope.items?.find((candidate: { id: string; valid: boolean; issues?: { message: string }[] }) => candidate.id === "sdable-boundary-check");
  const hasDeltaFailure = item?.issues?.some((issue: { message: string }) => issue.message.includes("at least one delta"));
  if (validation.status === 0 || item?.valid !== false || !hasDeltaFailure) {
    throw new Error("OpenSpec no-delta validation did not preserve the controlled boundary");
  }

  fs.appendFileSync(path.join(changeRoot, ".openspec.yaml"), "skip_specs: true\n");
  const noSpecValidation = run(tempRoot, ["validate", "sdable-boundary-check", "--json"]);
  const noSpecEnvelope = JSON.parse(noSpecValidation.stdout);
  const noSpecItem = noSpecEnvelope.items?.find((candidate: { id: string; valid: boolean; issues?: { message: string }[] }) => candidate.id === "sdable-boundary-check");
  if (noSpecValidation.status !== 0 || noSpecItem?.valid !== true) {
    throw new Error("OpenSpec skip_specs marker did not admit an explicit no-Spec Change");
  }

  const nestedWorktree = path.join(tempRoot, ".sdable", "worktree", "definition-change");
  fs.mkdirSync(path.join(nestedWorktree, "openspec", "changes"), { recursive: true });
  const nestedChange = run(nestedWorktree, [
    "new",
    "change",
    "nested-boundary-check",
    "--description",
    "Check nested managed worktree isolation",
    "--goal",
    "Keep OpenSpec writes inside the managed worktree",
    "--schema",
    "spec-driven",
    "--json",
  ]);
  if (nestedChange.status !== 0) throw new Error(nestedChange.stderr || "nested OpenSpec new change failed");
  const nestedEnvelope = JSON.parse(nestedChange.stdout);
  const reportedNestedRoot = nestedEnvelope.root?.path;
  if (!reportedNestedRoot || fs.realpathSync(reportedNestedRoot) !== fs.realpathSync(nestedWorktree)) {
    throw new Error(`nested OpenSpec command selected a different root: ${nestedEnvelope.root?.path ?? "missing"}`);
  }
  if (!fs.existsSync(path.join(nestedWorktree, "openspec", "changes", "nested-boundary-check"))) {
    throw new Error("nested OpenSpec change was not created inside the managed worktree");
  }
  if (fs.existsSync(path.join(tempRoot, "openspec", "changes", "nested-boundary-check"))) {
    throw new Error("nested OpenSpec change escaped into the parent project root");
  }
} finally {
  fs.rmSync(tempRoot, { recursive: true, force: true });
}

}, 30_000);

test("show retains Requirement and named Scenario Markdown while strict validation uses normative prose", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "sdable-requirement-markdown-"));
  try {
    const name = "read-source";
    const change = path.join(root, "openspec", "changes", name);
    const spec = path.join(change, "specs", "reader", "spec.md");
    fs.mkdirSync(path.dirname(spec), { recursive: true });
    fs.writeFileSync(path.join(change, "proposal.md"), "## Why\nRead the source Markdown.\n\n## What Changes\n- Preserve the source layout.\n");
    const source = ["## ADDED Requirements", "### Requirement: Reader", requirementMarkdown.content, ...requirementMarkdown.scenarios].join("\n\n");
    fs.writeFileSync(spec, source);
    const validate = () => run(root, ["validate", name, "--strict", "--json", "--no-interactive"]);
    expect(validate().status).toBe(0);
    const result = run(root, ["show", name, "--json", "--deltas-only", "--no-interactive"]);
    expect(result.status, result.stderr).toBe(0);
    expect(JSON.parse(result.stdout).deltas[0].requirement).toEqual({
      name: "Reader",
      text: requirementMarkdown.content,
      scenarios: requirementMarkdown.scenarios.map(rawText => ({
        name: rawText.match(/^#### Scenario: (.+)$/m)?.[1],
        rawText,
      })),
    });
    fs.writeFileSync(spec, source.replace("reader SHALL", "reader can").replace("nested code", "SHALL appear only in code"));
    const rejected = validate();
    expect(rejected.status).toBe(1);
    expect(JSON.parse(rejected.stdout).items[0].valid).toBe(false);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
}, 30_000);
