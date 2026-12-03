import { createHash } from "node:crypto";
import {
  inspectProjectedChange,
  inspectProjectedCurrentSpecs,
  type ProjectedRequirement,
} from "./openspec-projection.ts";

export interface ScenarioRecord {
  id: string;
  address: string;
  capability: string;
  requirement: string;
  scenario: string;
  requirementText: string;
  scenarioText: string;
}

export function scenarioAddress(capability: string, requirement: string, scenario: string) {
  return `${capability}\u0000${requirement}\u0000${scenario}`;
}

export function scenarioId(address: string) {
  return `sc-${createHash("sha256").update(address).digest("hex")}`;
}

export function inspectCurrentScenarios(root = process.cwd(), environment: NodeJS.ProcessEnv = process.env) {
  return projectScenarios(inspectProjectedCurrentSpecs(root, environment));
}

export function inspectChangeScenarios(root: string, change: string, environment: NodeJS.ProcessEnv = process.env) {
  return projectScenarios(inspectProjectedChange(root, change, environment));
}

function projectScenarios(requirements: readonly ProjectedRequirement[]) {
  const scenarios: ScenarioRecord[] = requirements
    .flatMap((requirement) => requirement.scenarios.map((scenario) => Object.freeze({
      capability: requirement.capability,
      requirement: requirement.name,
      scenario: scenario.name,
      requirementText: normalizeScenarioText(requirement.text),
      scenarioText: normalizeScenarioText(scenarioBody(scenario.rawText)),
      address: scenarioAddress(requirement.capability, requirement.name, scenario.name),
      id: scenarioId(scenarioAddress(requirement.capability, requirement.name, scenario.name)),
    })))
    .sort((left, right) => left.address.localeCompare(right.address));
  const duplicates = scenarios.filter((item, index) =>
    index > 0 && item.address === scenarios[index - 1]?.address
  );
  if (duplicates.length > 0) {
    throw new Error(`duplicate OpenSpec Scenario address: ${duplicates[0]?.address}`);
  }
  return Object.freeze(scenarios);
}

export function scenarioSetDigest(scenarios: readonly ScenarioRecord[]) {
  return digest(scenarios.map(({ capability, requirement, scenario, requirementText, scenarioText }) => ({
    capability,
    requirement,
    scenario,
    requirementText: normalizeScenarioText(requirementText),
    scenarioText: normalizeScenarioText(scenarioText),
  })));
}

export function digest(value: unknown) {
  const serialized = stableJson(value);
  if (serialized === undefined) throw new TypeError("Cannot hash a value without a JSON representation");
  return createHash("sha256").update(serialized).digest("hex");
}

export function normalizeScenarioText(value: string) {
  return value
    .replace(/\r\n/g, "\n")
    .replace(/\n[ \t]*\n(?:[ \t]*\n)*/g, "\n")
    .replace(/^[ \t]+/gm, "")
    .trim()
    .replace(/[ \t]+$/gm, "");
}

function scenarioBody(value: string) {
  const source = value.trimStart();
  if (!source.startsWith("#### Scenario:")) return source;
  const newline = source.indexOf("\n");
  return newline < 0 ? "" : source.slice(newline + 1).replace(/^\n+/, "");
}

function stableJson(value: unknown): string | undefined {
  if (Array.isArray(value)) return `[${value.map(stableJson).join(",")}]`;
  if (value && typeof value === "object") {
    const entries: [string, unknown][] = Object.entries(value);
    return `{${entries.sort(([left], [right]) => left < right ? -1 : left > right ? 1 : 0).map(([key, item]) => `${JSON.stringify(key)}:${stableJson(item)}`).join(",")}}`;
  }
  return JSON.stringify(value);
}
