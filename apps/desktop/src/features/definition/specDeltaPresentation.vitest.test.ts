import assert from "node:assert/strict";
import { test } from "vitest";
import { compareSpecDelta, compareSpecRevision, parseSpecRequirements, requirementComparisonChanged } from "./specDeltaPresentation";

const scenarios = (from: number, to: number, change?: string) =>
  Array.from({ length: to - from + 1 }, (_, index) => {
    const number = from + index;
    return `#### Scenario: S${number}\n\n- **WHEN** input ${change ?? number}\n- **THEN** result ${change ?? number}`;
  }).join("\n\n");

const delta = `## MODIFIED Requirements

### Requirement: Shared reader

The reader SHALL show the fixed Current Spec.

${scenarios(1, 8, undefined).replace("input 8", "input changed").replace("result 8", "result changed")}
`;

const baseline = `# capability Specification

## Purpose

Read proposals.

## Requirements

### Requirement: Shared reader

The reader SHALL show the fixed Current Spec.

${scenarios(1, 8, undefined)}
`;

test("one changed Scenario keeps the other seven as carried text", () => {
  const [comparison] = compareSpecDelta([{ capability: "capability", content: delta }], [{ capability: "capability", content: baseline }]);
  assert.equal(comparison?.requirements.length, 1);
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.operation, "modified");
  assert.equal(requirement.carried.length, 7);
  assert.deepEqual(requirement.scenarios.map(scenario => scenario.change), ["modified"]);
  assert.equal(requirement.scenarios[0]!.title, "S8");
  assert.equal(requirement.body.rows.every(row => row.change === "same"), true);
});

test("a changed Requirement body is visible while every Scenario stays carried", () => {
  const changed = delta.replace("The reader SHALL show the fixed Current Spec.", "The reader MUST show the fixed Current Spec and its diff.");
  const [comparison] = compareSpecDelta([{ capability: "capability", content: changed }], [{ capability: "capability", content: baseline }]);
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.body.status, "changed");
  const modified = requirement.body.rows.find(row => row.change === "modified");
  assert.equal(modified?.before?.source, "The reader SHALL show the fixed Current Spec.");
  assert.equal(modified?.proposed?.source, "The reader MUST show the fixed Current Spec and its diff.");
  assert.equal(requirement.carried.length, 7);
});

test("a capability added by the proposal has no carried baselines", () => {
  const [comparison] = compareSpecDelta([{ capability: "new-capability", content: delta }], []);
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.carried.length, 0);
  assert.equal(requirement.scenarios.length, 8);
  assert.equal(requirement.scenarios.every(scenario => scenario.change === "added"), true);
  assert.equal(requirement.body.status, "added");
});

test("a removed Requirement reads its baseline body and Scenarios", () => {
  const removed = "## REMOVED Requirements\n\n### Requirement: Shared reader\n";
  const [comparison] = compareSpecDelta([{ capability: "capability", content: removed }], [{ capability: "capability", content: baseline }]);
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.operation, "removed");
  assert.equal(requirement.body.status, "removed");
  assert.equal(requirement.scenarios.length, 8);
  assert.equal(requirement.scenarios.every(scenario => scenario.change === "removed"), true);
});

test("an explicit rename reads both titles and the unchanged baseline text", () => {
  const renamed = "## RENAMED Requirements\n\n- FROM: `### Requirement: Shared reader`\n- TO: `### Requirement: Proposal reader`\n";
  const [comparison] = compareSpecDelta([{ capability: "capability", content: renamed }], [{ capability: "capability", content: baseline }]);
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.operation, "renamed");
  assert.equal(requirement.previousTitle, "Shared reader");
  assert.equal(requirement.title, "Proposal reader");
  assert.equal(requirement.unchangedScenarios?.length, 8);
});

test("headings inside code fences stay part of the Scenario body", () => {
  const fenced = `### Requirement: Reader\n\nText.\n\n#### Scenario: Fence\n\n\`\`\`md\n### Requirement: Not a heading\n\`\`\`\n`;
  const requirements = parseSpecRequirements(fenced, "current");
  assert.equal(requirements.length, 1);
  assert.equal(requirements[0]!.scenarios.length, 1);
  assert.match(requirements[0]!.scenarios[0]!.body, /### Requirement: Not a heading/);
});

test("CRLF and trailing whitespace do not hide carried Scenarios", () => {
  const [comparison] = compareSpecDelta(
    [{ capability: "capability", content: baseline.replace(/\n/g, "\r\n") }],
    [{ capability: "capability", content: delta.replace(/\n/g, "\r\n").replace("input 8", "input changed") }],
  );
  assert.equal(comparison!.requirements[0]!.carried.length, 7);
});

const revisionBase = `## MODIFIED Requirements

### Requirement: Shared reader

The reader SHALL show the fixed Current Spec.

${scenarios(1, 8)}
`;

test("a revision compared with its own previous draft carries every proposed Scenario", () => {
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: revisionBase }],
    [{ capability: "capability", content: revisionBase }],
  );
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.operation, "modified");
  assert.equal(requirement.body.status, "same");
  assert.equal(requirement.scenarios.length, 0);
  assert.equal(requirement.carried.length, 8);
  assert.equal(requirementComparisonChanged(requirement), false);
});

test("a revision change to one existing Scenario keeps the other seven carried", () => {
  const next = revisionBase.replace("input 8", "input revised").replace("result 8", "result revised");
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: next }],
    [{ capability: "capability", content: revisionBase }],
  );
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.operation, "modified");
  assert.equal(requirement.body.status, "same");
  assert.deepEqual(requirement.scenarios.map(scenario => scenario.change), ["modified"]);
  assert.equal(requirement.scenarios[0]!.title, "S8");
  assert.equal(requirement.carried.length, 7);
  assert.equal(requirementComparisonChanged(requirement), true);
});

test("a Requirement already proposed by the previous draft is not added again", () => {
  const added = `## ADDED Requirements\n\n### Requirement: Shared reader\n\nThe reader SHALL stay.\n\n${scenarios(1, 2)}`;
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: added }],
    [{ capability: "capability", content: added }],
  );
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.operation, "modified");
  assert.equal(requirement.scenarios.length, 0);
  assert.equal(requirement.carried.length, 2);
  assert.equal(requirementComparisonChanged(requirement), false);
});

test("a Scenario first proposed by this revision is the only added text", () => {
  const next = revisionBase + "\n#### Scenario: S9\n\n- **WHEN** input 9\n- **THEN** result 9\n";
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: next }],
    [{ capability: "capability", content: revisionBase }],
  );
  const requirement = comparison!.requirements[0]!;
  assert.deepEqual(requirement.scenarios.map(scenario => scenario.change), ["added"]);
  assert.equal(requirement.scenarios[0]!.title, "S9");
  assert.equal(requirement.carried.length, 8);
});

test("a capability removed by this revision reads the previous draft as removed", () => {
  const previous = `## ADDED Requirements\n\n### Requirement: Gone\n\nThe system SHALL stay gone.\n\n${scenarios(1, 1)}`;
  const comparison = compareSpecRevision([], [{ capability: "gone", content: previous }]);
  assert.deepEqual(comparison.map(item => item.capability), ["gone"]);
  const requirement = comparison[0]!.requirements[0]!;
  assert.equal(requirement.operation, "removed");
  assert.equal(requirement.body.status, "removed");
  assert.deepEqual(requirement.scenarios.map(scenario => scenario.change), ["removed"]);
});

test("a Requirement withdrawn from the same capability is reported as removed", () => {
  const previous = `## MODIFIED Requirements

### Requirement: Shared reader

The reader SHALL keep the shared promise.

${scenarios(1, 2)}

### Requirement: Withdrawn

The system SHALL withdraw this promise.

#### Scenario: Gone

- **WHEN** the revision applies
- **THEN** the promise is gone`;
  const next = `## MODIFIED Requirements

### Requirement: Shared reader

The reader SHALL keep the shared promise.

${scenarios(1, 2)}`;
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: next }],
    [{ capability: "capability", content: previous }],
  );
  const withdrawn = comparison!.requirements.find(requirement => requirement.title === "Withdrawn")!;
  assert.equal(withdrawn.operation, "removed");
  assert.equal(withdrawn.body.status, "removed");
  assert.deepEqual(withdrawn.scenarios.map(scenario => scenario.title), ["Gone"]);
  assert.equal(requirementComparisonChanged(withdrawn), true);
  const kept = comparison!.requirements.find(requirement => requirement.title === "Shared reader")!;
  assert.equal(requirementComparisonChanged(kept), false);
});

test("a rename already proposed by the previous draft stays carried", () => {
  const renamed = `## RENAMED Requirements

- FROM: \`### Requirement: Old reader\`
- TO: \`### Requirement: New reader\`
`;
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: renamed }],
    [{ capability: "capability", content: renamed }],
  );
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.operation, "renamed");
  assert.equal(requirement.previousTitle, "Old reader");
  assert.equal(requirement.title, "New reader");
  assert.equal(requirement.carriedRename, true);
  assert.equal(requirementComparisonChanged(requirement), false);
});

test("a rename new to this revision is reported as a change", () => {
  const renamed = `## RENAMED Requirements

- FROM: \`### Requirement: Old reader\`
- TO: \`### Requirement: New reader\`
`;
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: renamed }],
    [{ capability: "capability", content: "## MODIFIED Requirements\n\n### Requirement: Old reader\n\nBody." }],
  );
  const requirement = comparison!.requirements[0]!;
  assert.equal(requirement.operation, "renamed");
  assert.equal(requirement.carriedRename, undefined);
  assert.equal(requirementComparisonChanged(requirement), true);
});

test("an empty proposed Spec set reports the previous Requirements as removed", () => {
  const previous = `## MODIFIED Requirements

### Requirement: Gone

The system SHALL stay gone.

#### Scenario: Removed

- **WHEN** the revision applies
- **THEN** the promise is gone`;
  const comparison = compareSpecRevision([], [{ capability: "capability", content: previous }]);
  assert.deepEqual(comparison.map(item => item.capability), ["capability"]);
  const requirement = comparison[0]!.requirements[0]!;
  assert.equal(requirement.title, "Gone");
  assert.equal(requirement.operation, "removed");
  assert.equal(requirementComparisonChanged(requirement), true);
});

test("a rename withdrawn by this revision is reported as removed", () => {
  const renamed = `## RENAMED Requirements

- FROM: \`### Requirement: Old reader\`
- TO: \`### Requirement: New reader\`
`;
  const other = `## MODIFIED Requirements

### Requirement: Other

Body.`;
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: other }],
    [{ capability: "capability", content: renamed }],
  );
  const withdrawn = comparison!.requirements.find(requirement => requirement.title === "New reader")!;
  assert.equal(withdrawn.operation, "removed");
  assert.equal(withdrawn.previousTitle, "Old reader");
  assert.equal(requirementComparisonChanged(withdrawn), true);
  const added = comparison!.requirements.find(requirement => requirement.title === "Other")!;
  assert.equal(added.operation, "added");
});

test("a carried rename is not also reported as withdrawn", () => {
  const renamed = `## RENAMED Requirements

- FROM: \`### Requirement: Old reader\`
- TO: \`### Requirement: New reader\`
`;
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: renamed }],
    [{ capability: "capability", content: renamed }],
  );
  assert.equal(comparison!.requirements.length, 1);
  assert.equal(comparison!.requirements[0]!.carriedRename, true);
});

test("removing a capability that only proposed a rename reports the removed rename", () => {
  const renamed = `## RENAMED Requirements

- FROM: \`### Requirement: Old reader\`
- TO: \`### Requirement: New reader\`
`;
  const comparison = compareSpecRevision([], [{ capability: "capability", content: renamed }]);
  assert.deepEqual(comparison.map(item => item.capability), ["capability"]);
  const requirement = comparison[0]!.requirements[0]!;
  assert.equal(requirement.operation, "removed");
  assert.equal(requirement.previousTitle, "Old reader");
  assert.equal(requirement.title, "New reader");
  assert.equal(requirementComparisonChanged(requirement), true);
});

test("a previous rename target kept through another operation is not reported as added", () => {
  const renamed = `## RENAMED Requirements

- FROM: \`### Requirement: Old reader\`
- TO: \`### Requirement: New reader\`
`;
  const modified = `## MODIFIED Requirements

### Requirement: New reader

The reader SHALL keep the proposed name.

#### Scenario: Keep

- **WHEN** Human reads
- **THEN** keep the name`;
  const [comparison] = compareSpecRevision(
    [{ capability: "capability", content: modified }],
    [{ capability: "capability", content: renamed }],
  );
  const requirement = comparison!.requirements.find(item => item.title === "New reader")!;
  assert.equal(requirement.operation, "modified");
  assert.equal(requirementComparisonChanged(requirement), true);
  assert.equal(comparison!.requirements.some(item => item.operation === "removed" && item.title === "New reader"), false);
});
