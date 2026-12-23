import { compareMarkdown, type MarkdownComparison } from "./definitionRevisionDiff";

export type SpecOperation = "added" | "modified" | "removed" | "renamed";

export type SpecScenarioText = {
  title: string;
  body: string;
  startLine?: number;
};

export type ParsedSpecRequirement = {
  operation: SpecOperation;
  title: string;
  previousTitle?: string | undefined;
  body: string;
  bodyStartLine?: number;
  scenarios: SpecScenarioText[];
};

export type SpecScenarioChange = {
  change: "added" | "removed" | "modified";
  title: string;
  before?: SpecScenarioText | undefined;
  proposed?: SpecScenarioText | undefined;
};

export type SpecRequirementComparison = {
  operation: SpecOperation;
  title: string;
  previousTitle?: string | undefined;
  body: MarkdownComparison;
  scenarios: SpecScenarioChange[];
  carried: SpecScenarioText[];
  unchangedScenarios?: SpecScenarioText[] | undefined;
  carriedRename?: boolean | undefined;
};

export type SpecDocumentComparison = {
  capability: string;
  requirements: SpecRequirementComparison[];
};

type SpecDocument = { capability: string; content: string };

type Fence = { marker: string; length: number } | null;

type SourceLine = { text: string; line: number };
type RawScenario = { title: string; body: SourceLine[] };

type RawRequirement = {
  operation: SpecOperation;
  title: string;
  previousTitle?: string | undefined;
  body: SourceLine[];
  scenarios: RawScenario[];
};

const operationSection = /^##\s+(ADDED|MODIFIED|REMOVED|RENAMED)\s+Requirements\s*$/i;
const requirementHeading = /^###\s+Requirement:\s*(.+?)\s*#*\s*$/;
const scenarioHeading = /^####\s+Scenario:\s*(.+?)\s*#*\s*$/;
const renameFrom = /^-\s+FROM:\s*`?#{1,6}\s*Requirement:\s*(.+?)`?\s*$/i;
const renameTo = /^-\s+TO:\s*`?#{1,6}\s*Requirement:\s*(.+?)`?\s*$/i;

export function normalizeSpecText(value: string): string {
  return value
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map(line => line.replace(/[ \t]+$/, ""))
    .join("\n")
    .replace(/^\n+/, "")
    .replace(/\n+$/, "");
}

function joinTracked(lines: readonly SourceLine[]): { text: string; startLine?: number } {
  if (lines.length === 0) return { text: "" };
  let start = 0;
  while (start < lines.length && lines[start]!.text.replace(/[ \t]+$/, "") === "") start += 1;
  const first = lines[Math.min(start, lines.length - 1)]!;
  return { text: normalizeSpecText(lines.map(line => line.text).join("\n")), startLine: first.line };
}

function nextFence(fence: Fence, line: string): Fence {
  const marker = /^\s*(`{3,}|~{3,})/.exec(line)?.[1];
  if (!marker) return fence;
  if (!fence) return { marker: marker[0]!, length: marker.length };
  return marker[0] === fence.marker && marker.length >= fence.length
    ? null
    : fence;
}

function finishRequirement(requirement: RawRequirement | null, target: ParsedSpecRequirement[]) {
  if (!requirement) return;
  const body = joinTracked(requirement.body);
  target.push({
    operation: requirement.operation,
    title: requirement.title,
    ...(requirement.previousTitle === undefined ? {} : { previousTitle: requirement.previousTitle }),
    body: body.text,
    ...(body.startLine === undefined ? {} : { bodyStartLine: body.startLine }),
    scenarios: requirement.scenarios.map(scenario => {
      const joined = joinTracked(scenario.body);
      return { title: scenario.title, body: joined.text, ...(joined.startLine === undefined ? {} : { startLine: joined.startLine }) };
    }),
  });
}

export function parseSpecRequirements(content: string, mode: "delta" | "current"): ParsedSpecRequirement[] {
  const requirements: ParsedSpecRequirement[] = [];
  let fence: Fence = null;
  let operation: SpecOperation = "modified";
  let requirement: RawRequirement | null = null;
  let scenario: RawScenario | null = null;
  let renameSource: string | null = null;

  const flush = () => {
    finishRequirement(requirement, requirements);
    requirement = null;
    scenario = null;
  };

  for (const [index, line] of content.replace(/\r\n?/g, "\n").split("\n").entries()) {
    const sourceLine: SourceLine = { text: line, line: index + 1 };
    const previousFence = fence;
    fence = nextFence(fence, line);
    if (previousFence || fence) {
      if (scenario) scenario.body.push(sourceLine);
      else if (requirement) requirement.body.push(sourceLine);
      continue;
    }
    const section = operationSection.exec(line);
    if (section) {
      flush();
      operation = section[1]!.toLowerCase() as SpecOperation;
      renameSource = null;
      continue;
    }
    if (/^##\s+/.test(line)) {
      flush();
      operation = "modified";
      renameSource = null;
      continue;
    }
    if (mode === "delta" && operation === "renamed") {
      const from = renameFrom.exec(line);
      if (from) {
        renameSource = from[1]!;
        continue;
      }
      const to = renameTo.exec(line);
      if (to && renameSource !== null) {
        requirements.push({ operation: "renamed", title: to[1]!, previousTitle: renameSource, body: "", scenarios: [] });
        renameSource = null;
      }
      continue;
    }
    const heading = requirementHeading.exec(line);
    if (heading) {
      flush();
      requirement = { operation, title: heading[1]!, body: [], scenarios: [] };
      continue;
    }
    if (/^###\s+/.test(line)) {
      flush();
      continue;
    }
    const scenarioMatch = scenarioHeading.exec(line);
    if (scenarioMatch && requirement) {
      scenario = { title: scenarioMatch[1]!, body: [] };
      requirement.scenarios.push(scenario);
      continue;
    }
    if (/^####\s+/.test(line)) {
      scenario = null;
      continue;
    }
    if (scenario) scenario.body.push(sourceLine);
    else if (requirement) requirement.body.push(sourceLine);
  }
  flush();
  return requirements;
}

function scenarioChanges(
  proposed: readonly SpecScenarioText[],
  baseline: readonly SpecScenarioText[] | undefined,
): { scenarios: SpecScenarioChange[]; carried: SpecScenarioText[] } {
  const matched = new Map((baseline ?? []).map(scenario => [scenario.title, scenario]));
  const carried: SpecScenarioText[] = [];
  const scenarios: SpecScenarioChange[] = [];
  for (const scenario of proposed) {
    const prior = matched.get(scenario.title);
    if (prior && normalizeSpecText(prior.body) === normalizeSpecText(scenario.body)) {
      carried.push(scenario);
      matched.delete(scenario.title);
    } else if (prior) {
      matched.delete(scenario.title);
      scenarios.push({ change: "modified", title: scenario.title, before: prior, proposed: scenario });
    } else {
      scenarios.push({ change: "added", title: scenario.title, proposed: scenario });
    }
  }
  for (const prior of baseline ?? []) {
    if (matched.has(prior.title)) scenarios.push({ change: "removed", title: prior.title, before: prior });
  }
  return { scenarios, carried };
}

function compareRequirement(
  requirement: ParsedSpecRequirement,
  baseline: ReadonlyMap<string, ParsedSpecRequirement>,
): SpecRequirementComparison {
  if (requirement.operation === "renamed") {
    const prior = requirement.previousTitle === undefined ? undefined : baseline.get(requirement.previousTitle);
    return {
      operation: "renamed",
      title: requirement.title,
      ...(requirement.previousTitle === undefined ? {} : { previousTitle: requirement.previousTitle }),
      body: compareMarkdown(prior?.body, prior?.body ?? "", prior?.bodyStartLine ?? 1, prior?.bodyStartLine ?? 1),
      scenarios: [],
      carried: [],
      unchangedScenarios: prior?.scenarios ?? [],
    };
  }
  const prior = baseline.get(requirement.title);
  if (requirement.operation === "added" || (!prior && requirement.operation === "modified")) {
    return {
      operation: requirement.operation,
      title: requirement.title,
      body: compareMarkdown(undefined, requirement.body, 1, requirement.bodyStartLine ?? 1),
      scenarios: requirement.scenarios.map(scenario => ({ change: "added", title: scenario.title, proposed: scenario })),
      carried: [],
    };
  }
  if (requirement.operation === "removed") {
    const removed = prior?.scenarios ?? requirement.scenarios;
    return {
      operation: "removed",
      title: requirement.title,
      body: compareMarkdown(prior?.body ?? requirement.body, undefined, (prior ?? requirement).bodyStartLine ?? 1, 1),
      scenarios: removed.map(scenario => ({ change: "removed", title: scenario.title, before: scenario })),
      carried: [],
    };
  }
  const compared = scenarioChanges(requirement.scenarios, prior?.scenarios);
  return {
    operation: "modified",
    title: requirement.title,
    body: compareMarkdown(prior?.body, requirement.body, prior?.bodyStartLine ?? 1, requirement.bodyStartLine ?? 1),
    scenarios: compared.scenarios,
    carried: compared.carried,
  };
}

export function compareSpecDelta(
  specs: readonly SpecDocument[],
  currentSpecs: readonly SpecDocument[],
): SpecDocumentComparison[] {
  const current = new Map(currentSpecs.map(spec => [spec.capability, spec.content]));
  return specs.map(spec => {
    const content = current.get(spec.capability);
    const baseline = new Map(
      (content === undefined ? [] : parseSpecRequirements(content, "current")).map(requirement => [requirement.title, requirement]),
    );
    return {
      capability: spec.capability,
      requirements: parseSpecRequirements(spec.content, "delta").map(requirement => compareRequirement(requirement, baseline)),
    };
  });
}

function removedRequirement(requirement: ParsedSpecRequirement): SpecRequirementComparison {
  return {
    operation: "removed",
    title: requirement.title,
    body: compareMarkdown(requirement.body, undefined, requirement.bodyStartLine ?? 1, 1),
    scenarios: requirement.scenarios.map(scenario => ({ change: "removed", title: scenario.title, before: scenario })),
    carried: [],
  };
}

function renamePair(requirement: ParsedSpecRequirement): string | undefined {
  return requirement.operation === "renamed" && requirement.previousTitle !== undefined
    ? requirement.previousTitle + "\u0000" + requirement.title
    : undefined;
}

function removedRename(requirement: ParsedSpecRequirement): SpecRequirementComparison {
  return {
    operation: "removed",
    title: requirement.title,
    previousTitle: requirement.previousTitle,
    body: compareMarkdown(undefined, undefined),
    scenarios: [],
    carried: [],
  };
}

function compareRevisionRequirement(
  requirement: ParsedSpecRequirement,
  baseline: ReadonlyMap<string, ParsedSpecRequirement>,
  previousRenames: ReadonlySet<string>,
  previousRenameTargets: ReadonlySet<string>,
): SpecRequirementComparison {
  if (requirement.operation === "renamed") {
    const pair = renamePair(requirement);
    if (pair !== undefined && previousRenames.has(pair)) {
      return {
        operation: "renamed",
        title: requirement.title,
        previousTitle: requirement.previousTitle,
        body: compareMarkdown(undefined, undefined),
        scenarios: [],
        carried: [],
        unchangedScenarios: [],
        carriedRename: true,
      };
    }
    return compareRequirement(requirement, baseline);
  }
  const prior = baseline.get(requirement.title);
  if (requirement.operation === "removed") {
    return {
      operation: "removed",
      title: requirement.title,
      body: compareMarkdown(prior?.body ?? requirement.body, undefined, (prior ?? requirement).bodyStartLine ?? 1, 1),
      scenarios: (prior?.scenarios ?? requirement.scenarios).map(scenario => ({ change: "removed", title: scenario.title, before: scenario })),
      carried: [],
    };
  }
  if (!prior) {
    return {
      operation: previousRenameTargets.has(requirement.title) ? "modified" : "added",
      title: requirement.title,
      body: compareMarkdown(undefined, requirement.body, 1, requirement.bodyStartLine ?? 1),
      scenarios: requirement.scenarios.map(scenario => ({ change: "added", title: scenario.title, proposed: scenario })),
      carried: [],
    };
  }
  const compared = scenarioChanges(requirement.scenarios, prior.scenarios);
  return {
    operation: "modified",
    title: requirement.title,
    body: compareMarkdown(prior.body, requirement.body, prior.bodyStartLine ?? 1, requirement.bodyStartLine ?? 1),
    scenarios: compared.scenarios,
    carried: compared.carried,
  };
}

function compareRevisionCapability(capability: string, previousContent: string | undefined, content: string | undefined): SpecDocumentComparison {
  const previousRequirements = previousContent === undefined ? [] : parseSpecRequirements(previousContent, "delta");
  const previousRenameRequirements = previousRequirements.filter(requirement => renamePair(requirement) !== undefined);
  const baseline = new Map(
    (previousContent === undefined ? [] : parseSpecRequirements(previousContent, "current")).map(requirement => [requirement.title, requirement]),
  );
  if (content === undefined) {
    return {
      capability,
      requirements: [
        ...[...baseline.values()].map(removedRequirement),
        ...previousRenameRequirements.map(removedRename),
      ],
    };
  }
  const previousRenames = new Set(previousRenameRequirements.flatMap(requirement => {
    const pair = renamePair(requirement);
    return pair === undefined ? [] : [pair];
  }));
  const previousRenameTargets = new Set(previousRenameRequirements.map(requirement => requirement.title));
  const proposedRequirements = parseSpecRequirements(content, "delta");
  const proposedRenames = new Set(proposedRequirements.flatMap(requirement => {
    const pair = renamePair(requirement);
    return pair === undefined ? [] : [pair];
  }));
  const handled = new Set(proposedRequirements.flatMap(requirement => [
    requirement.title,
    ...(requirement.previousTitle === undefined ? [] : [requirement.previousTitle]),
  ]));
  const withdrawn = [...baseline.values()]
    .filter(requirement => !handled.has(requirement.title))
    .map(removedRequirement);
  const withdrawnRenames = previousRenameRequirements.flatMap(requirement => {
    const pair = renamePair(requirement);
    return pair === undefined || proposedRenames.has(pair) || handled.has(requirement.title) ? [] : [removedRename(requirement)];
  });
  return {
    capability,
    requirements: [
      ...proposedRequirements.map(requirement => compareRevisionRequirement(requirement, baseline, previousRenames, previousRenameTargets)),
      ...withdrawn,
      ...withdrawnRenames,
    ],
  };
}

export function compareSpecRevision(
  specs: readonly SpecDocument[],
  previousSpecs: readonly SpecDocument[],
): SpecDocumentComparison[] {
  const previous = new Map(previousSpecs.map(spec => [spec.capability, spec.content]));
  const proposed = new Map(specs.map(spec => [spec.capability, spec.content]));
  const capabilities = [...proposed.keys(), ...[...previous.keys()].filter(capability => !proposed.has(capability))];
  return capabilities.map(capability =>
    compareRevisionCapability(capability, previous.get(capability), proposed.get(capability)));
}

export function requirementComparisonChanged(requirement: SpecRequirementComparison): boolean {
  return requirement.carriedRename !== true
    && (requirement.operation !== "modified" || requirement.body.status !== "same" || requirement.scenarios.length > 0);
}
