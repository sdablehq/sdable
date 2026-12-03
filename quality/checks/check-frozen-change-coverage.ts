import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { basename, join, relative, resolve, sep } from "node:path";
import { inspectChangeScenarios, normalizeScenarioText } from "../spec-scenarios.ts";

type Requirement = { key: string; spec: string; content: string; scenarios: string[] };
type Binding = { id: string; requirementKey: string; requirementSha256: string; scenarioSha256: string };
type Material = {
  originalFile: string; targetFile?: string;
};

const [workspace, changeDirectory, coverageDirectory, manifestFile, changeId, revision, catalogVersion] = process.argv.slice(2);
assert.ok(workspace && changeDirectory && coverageDirectory && manifestFile && changeId
  && revision && /^[1-9]\d*$/.test(revision) && Number.isSafeInteger(Number(revision)) && catalogVersion,
"Usage: check-frozen-change-coverage.ts <workspace> <OpenSpec change directory> <coverage directory> <source manifest> <Sdable change id> <expected frozen revision> <expected scoped catalog version>");

const root = resolve(workspace);
const resolveIn = (directory: string, name: string) => {
  const file = resolve(directory, name);
  const within = relative(directory, file);
  assert.ok(within && within !== ".." && !within.startsWith(`..${sep}`), `Path outside ${directory}: ${name}`);
  return file;
};
const json = <T>(file: string): T => JSON.parse(readFileSync(file, "utf8"));
const hash = (value: string | Buffer) => createHash("sha256").update(value).digest("hex");
const manifest = json<{ definitionRevision: number; catalogVersion: string; materials: Material[] }>(resolveIn(root, manifestFile));
assert.equal(manifest.definitionRevision, Number(revision), "Source manifest belongs to a different frozen Definition revision");
assert.equal(manifest.catalogVersion, catalogVersion, "Source manifest belongs to a different Sdable catalog version");

const coveragePath = resolveIn(root, coverageDirectory);
const frozen = json<{ changeId: string; definitionRevision: number; requirements: Requirement[] }>(join(coveragePath, "frozen-requirements.json"));
const coverage = json<{ changeId: string; definitionRevision: number; scenarios: Binding[] }>(join(coveragePath, "scenario-coverage.json"));
for (const input of [frozen, coverage]) {
  assert.equal(input.changeId, changeId, "Coverage belongs to a different Change");
  assert.equal(input.definitionRevision, Number(revision), "Coverage belongs to a different frozen Definition revision");
}

const changePath = resolveIn(root, changeDirectory);
const verifiedFiles = new Set<string>();
const requirements: Requirement[] = [];
for (const material of manifest.materials) {
  const original = json<{ content: string; sources: { kind: string }[] }>(resolveIn(root, material.originalFile));
  if (original.sources.some(source => source.kind === "requirement")) requirements.push(JSON.parse(original.content));
  if (material.targetFile) {
    assert.ok(original.sources.some(source => source.kind === "recordedDefinition"));
    const target = resolveIn(changePath, relative(changePath, resolveIn(root, material.targetFile)));
    const bytes = readFileSync(target);
    assert.deepEqual(bytes, Buffer.from(original.content), material.targetFile);
    verifiedFiles.add(target);
  }
}
assert.deepEqual(frozen.requirements, requirements, "Frozen Requirements differ from the Sdable originals");

const canonical = (value: string) => normalizeScenarioText(
  value.replace(/^## (?:ADDED|MODIFIED|REMOVED|RENAMED) Requirements\s*$/gm, ""),
);
const specs = join(changePath, "specs");
function specFiles(directory: string): string[] {
  if (!existsSync(directory)) return [];
  return readdirSync(directory, { withFileTypes: true })
    .filter(entry => !entry.name.startsWith("."))
    .flatMap(entry => {
      const file = join(directory, entry.name);
      if (entry.isDirectory()) return specFiles(file);
      if (directory !== specs && entry.name === "spec.md" && entry.isSymbolicLink()) {
        throw new Error(`Frozen coverage does not support symlink Specs: ${relative(specs, file)}`);
      }
      return entry.isFile() && entry.name === "spec.md" && directory !== specs ? [file] : [];
    });
}
for (const file of specFiles(specs)) {
  assert.ok(verifiedFiles.has(file), `No frozen original for ${relative(specs, file)}`);
}
const scenarios = inspectChangeScenarios(root, basename(changePath));
const bindings = new Map(coverage.scenarios.map(binding => [binding.id, binding]));
assert.equal(bindings.size, coverage.scenarios.length, "Coverage contains duplicate Scenario bindings");
assert.deepEqual([...bindings.keys()].sort(), scenarios.map(scenario => scenario.id).sort());
const frozenByKey = new Map(requirements.map(requirement => [requirement.key, requirement]));
assert.equal(frozenByKey.size, requirements.length, "Duplicate frozen Requirement key");
assert.equal(scenarios.length, requirements.reduce((count, item) => count + item.scenarios.length, 0));
const remaining = new Map(requirements.map(requirement => [requirement.key, [...requirement.scenarios]]));
for (const scenario of scenarios) {
  const binding = bindings.get(scenario.id)!;
  const requirement = frozenByKey.get(binding.requirementKey);
  assert.ok(requirement && requirement.spec === scenario.capability);
  assert.equal(canonical(requirement.content), canonical(scenario.requirementText));
  assert.equal(binding.requirementSha256, hash(requirement.content));
  const originals = remaining.get(requirement.key)!;
  const index = originals.findIndex(text => canonical(text) === canonical(scenario.scenarioText)
    && hash(text) === binding.scenarioSha256);
  assert.ok(index !== -1, `Scenario differs from its frozen original or is already mapped: ${scenario.address}`);
  originals.splice(index, 1);
}
console.log(JSON.stringify({ changeId, definitionRevision: Number(revision), catalogVersion,
  requirements: requirements.length, scenarios: scenarios.length, result: "frozen-scenario-map-verified" }));
