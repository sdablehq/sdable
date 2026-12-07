import { afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import type { DefinitionDocuments } from "../../types/change";
import type { DefinitionRevisionProposal } from "../../types/agentInteraction";
import { DefinitionRevisionContent } from "./DefinitionRevisionContent";
import "../../styles/app.scss";

afterEach(async () => { await cleanup(); });

const scenario = (number: number) => `#### Scenario: S${number}\n\n- **WHEN** input ${number}\n- **THEN** result ${number}`;
const scenarios = () => Array.from({ length: 8 }, (_, index) => scenario(index + 1)).join("\n\n");

const previousSpecs = `## MODIFIED Requirements\n\n### Requirement: Shared reader\n\nThe reader SHALL show the fixed previous draft.\n\n${scenarios()}\n\n### Requirement: Stable\n\nStable body.\n\n#### Scenario: Hold\n\n- **WHEN** held\n- **THEN** stays`;
const nextSpecs = previousSpecs.replace("input 8", "changed input 8").replace("result 8", "changed result 8");

const paragraphs = Array.from({ length: 8 }, (_, index) => `Paragraph ${index}.`).join("\n\n");
const previousProposal = `## Why\nRecorded reason.\n\n## Details\n\n${paragraphs}\n\nTail.`;
const nextProposal = previousProposal.replace("Tail.", "Changed tail.");

const previousDocuments: DefinitionDocuments = {
  proposal: previousProposal,
  design: "## Design\nSame design.",
  tasks: "- [ ] Same task",
  specs: [{ capability: "capability", content: previousSpecs }],
};
const documents: DefinitionDocuments = {
  ...previousDocuments,
  proposal: nextProposal,
  specs: [{ capability: "capability", content: nextSpecs }],
};

const proposal: DefinitionRevisionProposal = {
  title: "New title",
  description: "New **description**",
  documents,
  actionable: true,
  unavailableReason: null,
  stage: "Ready",
  review: {
    previousTitle: "Old title",
    previousDescription: "Old description",
    previousDocuments,
    impact: { titleChanged: true, descriptionChanged: true, documentsChanged: true, definitionChanged: true },
  },
};

function tab(label: string) {
  return [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(node => node.textContent === label)!;
}

test("the overview lists the actual change, rationale and consequence and navigates to its document", async () => {
  await render(<DefinitionRevisionContent proposal={proposal} locale="zh-CN" />);
  expect([...document.querySelectorAll('[role="tab"]')].map(node => node.textContent))
    .toEqual(["总览", "描述", "Proposal", "Specs", "Design", "Tasks"]);
  expect(tab("总览").getAttribute("aria-selected")).toBe("true");
  expect(document.body.textContent).toContain("Old title");
  expect(document.body.textContent).toContain("New title");
  expect(document.body.textContent).toContain("Recorded reason.");
  expect(document.body.textContent).toContain("capability · Shared reader");
  expect(document.body.textContent).toContain("Change 回到 Running");
  expect(document.body.textContent).not.toContain("确认采纳");

  await userEvent.click([...document.querySelectorAll<HTMLButtonElement>("button")]
    .find(node => node.textContent?.includes("查看描述差异"))!);
  expect(tab("描述").getAttribute("aria-selected")).toBe("true");
  expect(document.querySelector('.definition-comparison__cell[data-change="removed"]')?.textContent).toContain("Old description");
  expect(document.querySelector('.definition-comparison__cell[data-change="added"]')?.textContent).toContain("New");
});

test("a previously proposed Requirement is carried while one changed Scenario shows its diff", async () => {
  await render(<DefinitionRevisionContent proposal={proposal} locale="zh-CN" />);
  await userEvent.click(tab("Specs"));

  const changed = document.querySelector('.definition-spec-reading__requirement[data-operation="modified"]')!;
  expect(changed.querySelector(".definition-spec-reading__scenario h5")?.textContent).toContain("场景：S8");
  expect(changed.querySelector('.definition-spec-reading__line[data-change="removed"]')?.textContent).toContain("input 8");
  expect(changed.querySelector('.definition-spec-reading__line[data-change="added"]')?.textContent).toContain("changed input 8");
  const carried = [...document.querySelectorAll<HTMLButtonElement>(".definition-spec-reading__carried > button")]
    .find(node => node.textContent === "查看沿用的 7 个场景")!;
  expect(carried.getAttribute("aria-expanded")).toBe("false");
  expect(document.body.textContent).not.toContain("场景：S1");
  await userEvent.click(carried);
  expect(document.body.textContent).toContain("场景：S1");

  const unchanged = [...document.querySelectorAll<HTMLElement>(".definition-spec-reading__unchanged")]
    .find(node => node.textContent?.includes("未修改的 1 条需求"))!;
  expect(unchanged).toBeTruthy();
  expect(unchanged.textContent).toContain("需求：Stable");
  expect(document.querySelector('.definition-spec-reading__requirement[data-operation="added"]')).toBeNull();
});

test("a document page compares against the fixed previous draft and can show the full proposed text", async () => {
  await render(<DefinitionRevisionContent proposal={proposal} locale="zh-CN" />);
  await userEvent.click(tab("Proposal"));
  expect(document.querySelector('.definition-spec-reading__line')).toBeNull();
  expect(document.querySelector('.definition-comparison__cell[data-change="removed"]')?.textContent).toContain("Tail.");
  expect(document.querySelector('.definition-comparison__cell[data-change="added"]')?.textContent).toContain("Changed tail.");
  const hidden = [...document.querySelectorAll<HTMLElement>(".definition-comparison__context")]
    .find(node => node.textContent?.includes("未改动的内容"))!;
  expect(hidden.hasAttribute("open")).toBe(false);
  const hiddenParagraph = [...hidden.querySelectorAll("p")].find(node => node.textContent === "Paragraph 3.")!;
  expect(hiddenParagraph.checkVisibility()).toBe(false);
  await userEvent.click(hidden.querySelector("summary")!);
  expect(hiddenParagraph.checkVisibility()).toBe(true);

  await userEvent.click([...document.querySelectorAll<HTMLButtonElement>("button")]
    .find(node => node.textContent === "查看完整拟采纳内容")!);
  expect(document.body.textContent).toContain("Changed tail.");
  expect(document.body.textContent).toContain("Paragraph 3.");
  expect(document.querySelector('.definition-comparison__cell[data-change="added"]')).toBeNull();
});

test("switching tabs keeps the chosen layout", async () => {
  await render(<DefinitionRevisionContent proposal={proposal} locale="zh-CN" />);
  await userEvent.click(tab("Proposal"));
  await userEvent.click([...document.querySelectorAll<HTMLButtonElement>("button")].find(node => node.textContent === "双栏")!);
  expect(document.querySelector('[data-layout="split"]')).not.toBeNull();
  await userEvent.click(tab("Design"));
  await userEvent.click(tab("Proposal"));
  expect(document.querySelector('[data-layout="split"]')).not.toBeNull();
});

test("an unchanged page only reports that the revision did not change it", async () => {
  await render(<DefinitionRevisionContent proposal={proposal} locale="zh-CN" />);
  await userEvent.click(tab("Design"));
  expect(document.body.textContent).toContain("本次未修改。");
  expect(document.querySelector(".definition-comparison")).toBeNull();
});

test("omitted and unrecorded previous material keep the registered proposal without inventing a diff", async () => {
  const unrecorded: DefinitionRevisionProposal = { description: "Registered description", documents, actionable: true, unavailableReason: null };
  await render(<DefinitionRevisionContent proposal={unrecorded} locale="zh-CN" />);
  await userEvent.click(tab("Proposal"));
  expect(document.body.textContent).toContain("此提案未记录修改前的精确内容");
  expect(document.body.textContent).toContain("Changed tail.");
  expect(document.querySelector('[data-change="added"], [data-change="removed"], [data-change="changed"]')).toBeNull();
  expect(document.querySelector(".definition-revision-content__toolbar")).toBeNull();
});

test("omitted documents state the carry-over instead of inventing a comparison", async () => {
  const omitted: DefinitionRevisionProposal = {
    description: "New description", actionable: true, unavailableReason: null,
    review: { previousDescription: "Old description", impact: { titleChanged: false, descriptionChanged: true, documentsChanged: false, definitionChanged: true } },
  };
  await render(<DefinitionRevisionContent proposal={omitted} locale="zh-CN" />);
  await userEvent.click(tab("Proposal"));
  expect(document.body.textContent).toContain("这次修订保留已确认的方案。");
  await userEvent.click(tab("描述"));
  expect(document.querySelector('.definition-comparison__cell[data-change="removed"]')?.textContent).toContain("Old description");

  const noDescription: DefinitionRevisionProposal = { documents, actionable: true, unavailableReason: null };
  await cleanup();
  await render(<DefinitionRevisionContent proposal={noDescription} locale="zh-CN" />);
  await userEvent.click(tab("描述"));
  expect(document.body.textContent).toContain("未提供描述，保持当前已确认描述不变。");
});

test("an empty proposed Spec set shows the previous Requirements as removed", async () => {
  const emptySpecs: DefinitionRevisionProposal = {
    ...proposal,
    documents: { ...documents, specs: [] },
    review: { ...proposal.review!, impact: { ...proposal.review!.impact, documentsChanged: true } },
  };
  await render(<DefinitionRevisionContent proposal={emptySpecs} locale="zh-CN" />);
  await userEvent.click(tab("Specs"));
  expect(document.body.textContent).not.toContain("此方案不涉及规范变更");
  const removed = [...document.querySelectorAll<HTMLElement>('.definition-spec-reading__requirement[data-operation="removed"]')]
    .map(node => node.textContent);
  expect(removed.some(text => text?.includes("Shared reader"))).toBe(true);
  expect(removed.some(text => text?.includes("Stable"))).toBe(true);
});

test("a rename withdrawn from the previous draft is visible on the Specs page", async () => {
  const renamed = `## RENAMED Requirements

- FROM: \`### Requirement: Old reader\`
- TO: \`### Requirement: New reader\`
`;
  const withdrawnRename: DefinitionRevisionProposal = {
    ...proposal,
    documents: { ...documents, specs: [{ capability: "capability", content: "## MODIFIED Requirements\n\n### Requirement: Other\n\nBody." }] },
    review: { ...proposal.review!,
      previousDocuments: { ...previousDocuments, specs: [{ capability: "capability", content: renamed }] },
      impact: { ...proposal.review!.impact, documentsChanged: true } },
  };
  await render(<DefinitionRevisionContent proposal={withdrawnRename} locale="zh-CN" />);
  await userEvent.click(tab("Specs"));
  const removed = [...document.querySelectorAll<HTMLElement>('.definition-spec-reading__requirement[data-operation="removed"]')];
  expect(removed.some(node => node.textContent?.includes("Old reader") && node.textContent?.includes("New reader"))).toBe(true);
  expect(document.body.textContent).not.toContain("本次未修改");
});

test("removing a capability that only proposed a rename still shows the removed rename", async () => {
  const renamed = `## RENAMED Requirements

- FROM: \`### Requirement: Old reader\`
- TO: \`### Requirement: New reader\`
`;
  const removedRename: DefinitionRevisionProposal = {
    ...proposal,
    documents: { ...documents, specs: [] },
    review: { ...proposal.review!,
      previousDocuments: { ...previousDocuments, specs: [{ capability: "capability", content: renamed }] },
      impact: { ...proposal.review!.impact, documentsChanged: true } },
  };
  await render(<DefinitionRevisionContent proposal={removedRename} locale="zh-CN" />);
  await userEvent.click(tab("Specs"));
  const removed = [...document.querySelectorAll<HTMLElement>('.definition-spec-reading__requirement[data-operation="removed"]')];
  expect(removed.some(node => node.textContent?.includes("Old reader") && node.textContent?.includes("New reader"))).toBe(true);
  expect(document.body.textContent).not.toContain("本次未修改");
});

test("an empty proposed Spec set does not claim no specification change in the full view", async () => {
  const emptySpecs: DefinitionRevisionProposal = {
    ...proposal,
    documents: { ...documents, specs: [] },
    review: { ...proposal.review!, impact: { ...proposal.review!.impact, documentsChanged: true } },
  };
  await render(<DefinitionRevisionContent proposal={emptySpecs} locale="zh-CN" />);
  await userEvent.click(tab("Specs"));
  await userEvent.click([...document.querySelectorAll<HTMLButtonElement>("button")]
    .find(node => node.textContent === "查看完整拟采纳内容")!);
  expect(document.body.textContent).not.toContain("此方案不涉及规范变更");
  expect(document.body.textContent).toContain("本次修订没有拟采纳的 Spec 条文。");
});

test("a previous rename target kept through another operation is not marked added", async () => {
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
  const crossForm: DefinitionRevisionProposal = {
    ...proposal,
    documents: { ...documents, specs: [{ capability: "capability", content: modified }] },
    review: { ...proposal.review!,
      previousDocuments: { ...previousDocuments, specs: [{ capability: "capability", content: renamed }] },
      impact: { ...proposal.review!.impact, documentsChanged: true } },
  };
  await render(<DefinitionRevisionContent proposal={crossForm} locale="zh-CN" />);
  await userEvent.click(tab("Specs"));
  const requirements = [...document.querySelectorAll<HTMLElement>(".definition-spec-reading__requirement")];
  expect(requirements.some(node => node.dataset.operation === "added" && node.textContent?.includes("New reader"))).toBe(false);
  expect(requirements.some(node => node.dataset.operation === "modified" && node.textContent?.includes("New reader"))).toBe(true);
});

test("external revisions read each submitted file by its relative path", async () => {
  const previousDocuments: DefinitionDocuments = {
    proposal: "", design: "", tasks: "", specs: [],
    files: [
      { path: "review.md", content: "## Review\nOld review content" },
      { path: "notes.md", content: "## Notes\nRemoved notes" },
    ],
  };
  const documents: DefinitionDocuments = {
    proposal: "", design: "", tasks: "", specs: [],
    files: [
      { path: "review.md", content: "## Review\nNew review content" },
      { path: "specs/admission/spec.md", content: "## ADDED Requirements\n\n### Requirement: File set" },
    ],
  };
  const external: DefinitionRevisionProposal = {
    documents,
    actionable: true, unavailableReason: null,
    review: {
      previousDocuments,
      impact: { titleChanged: false, descriptionChanged: false, documentsChanged: true, definitionChanged: true },
    },
  };
  await render(<DefinitionRevisionContent proposal={external} locale="zh-CN" />);
  expect([...document.querySelectorAll('[role="tab"]')].map(node => node.textContent))
    .toEqual(["总览", "描述", "review.md", "notes.md", "specs/admission/spec.md"]);

  await userEvent.click(tab("review.md"));
  expect(document.querySelector('.definition-comparison__cell[data-change="removed"]')?.textContent)
    .toContain("Old review content");
  expect(document.querySelector('.definition-comparison__cell[data-change="added"]')?.textContent)
    .toContain("New review content");

  await userEvent.click(tab("notes.md"));
  const removed = document.querySelector('.definition-comparison[data-status="removed"]');
  expect(removed?.textContent).toContain("Removed notes");

  await userEvent.click(tab("specs/admission/spec.md"));
  const added = document.querySelector('.definition-comparison[data-status="added"]');
  expect(added?.textContent).toContain("File set");
});
