import assert from "node:assert/strict";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, test } from "vitest";
import type { Change, DefinitionDocuments, DefinitionRevisionProposal } from "../../types/change";
import type { AgentInteractionRequest, DefinitionRevisionProposal as ReadProposal } from "../../types/agentInteraction";
import { locales } from "../../i18n/locales";
import { DefinitionRevisionContent } from "./DefinitionRevisionContent";
import { compareMarkdown } from "./definitionRevisionDiff";
import { InteractionDescription, InteractionHistory } from "../chat/InteractionContent";
import { DefinitionRevisionPanel } from "../projects/DefinitionRevisionPanel";
import { HistoryEventContent } from "../projects/history/HistoryEventContent";
import type { HistoryEvent } from "../../types/history";

describe("registered comparison and complete proposal reading", () => {
const proposal = {
  description: "Proposed target",
  actionable: true, unavailableReason: null,
  documents: {
    proposal: "## Why\nOriginal reason\n\n## What Changes\n- Preserve **the proposal**.\n\n## Impact\nUses [the boundary](https://example.com/boundary).",
    design: "## Design\nKeep `identity`.", tasks: "- [ ] Verify the boundary",
    specs: [{ capability: "delivery", content: "## MODIFIED Requirements\n### Requirement: Exact basis\nThe system SHALL preserve the basis.\n\n#### Scenario: Confirm\n- WHEN Human confirms\n- THEN apply exactly." }],
  },
} satisfies ReadProposal;
const render = (value: ReadProposal | null = proposal) => renderToStaticMarkup(createElement(DefinitionRevisionContent, { proposal: value, locale: "zh-CN" }));

test("the overview offers the shared six tabs and quotes the recorded rationale", () => {
  const html = render();
  for (const text of ["总览", "描述", "Proposal", "Specs", "Design", "Tasks", "提案说明与影响", "Original reason"]) assert.ok(html.includes(text), text);
  assert.match(html, /aria-selected="true"[^>]*>总览<\/button>/);
  assert.doesNotMatch(html, />变更<\/button>/);
  assert.match(html, /<strong>the proposal<\/strong>/);
  assert.match(html, /href="https:\/\/example.com\/boundary"/);
  assert.doesNotMatch(html, /Proposed target|Verify the boundary|Exact basis/);
});

test("historical proposals retain original content and diagnostics without inventing a basis", () => {
  const html = render({ ...proposal, actionable: false, unavailableReason: "Original basis cannot be read" });
  assert.doesNotMatch(html, /data-status="added"|data-status="removed"|data-status="changed"/);
  assert.match(html, /Original basis cannot be read/);
  assert.match(html, />Proposal<\/button>/);
  assert.doesNotMatch(html, /Registered basis|Human pending edit/);
  assert.match(render(null), /无法读取此提案的精确内容/);
});

test("a missing impact excerpt points to the complete Proposal", () => {
  const html = render({ ...proposal, documents: { ...proposal.documents, proposal: "## Appendix\nNo change section", specs: [] } });
  assert.match(html, /可在提案页阅读完整 Proposal/);
  assert.doesNotMatch(html, /No change section/);
});

test("quoted impact sections do not treat fenced examples as change headings", () => {
  const html = render({ ...proposal, documents: { ...proposal.documents, proposal: "## Appendix\n```md\n## What Changes\nExample only\n```\n## What Changes\nActual change\n## Design\nOther content" } });
  assert.equal(html.split("Actual change").length - 1, 1);
  assert.doesNotMatch(html, /Example only/);
});


});

describe("optional proposal snapshots and Core impact", () => {
const documents: DefinitionDocuments = {
  proposal: "## Why\nRead [the proposal](https://example.com/proposal).",
  design: "## Design\nKeep `scope`.", tasks: "- [ ] Verify",
  specs: [{ capability: "delivery", content: "### Requirement: Shared reading\nThe system SHALL preserve the recorded proposal.\n\n#### Scenario: Read\n- **WHEN** Human reads\n- **THEN** show the proposal" }],
};
function request(proposal: DefinitionRevisionProposal): AgentInteractionRequest {
  return { requestId: "exact", sessionId: "source", turnId: "turn", revision: 7, presentation: "blocker", processed: false,
    payload: { kind: "definitionRevision", arguments: { proposalRevision: 7, proposalFingerprint: "proposal", submissionFingerprint: "submission" } }, definitionProposal: { ...proposal, actionable: true, unavailableReason: null } };
}
const render = (proposal: DefinitionRevisionProposal & { stage?: "Draft" | "Running" | "Ready"; resultStage?: "Draft" | "Running" | "Ready" }, locale: "zh-CN" | "en-US" = "zh-CN") => renderToStaticMarkup(createElement(DefinitionRevisionContent, { proposal, locale }));

test("all nonempty field combinations offer the shared tabs and show persisted impact", () => {
  for (let mask = 1; mask < 8; mask++) {
    const proposal: DefinitionRevisionProposal = {
      ...(mask & 1 ? { title: "New title" } : {}), ...(mask & 2 ? { description: "New **Description**" } : {}), ...(mask & 4 ? { documents } : {}),
      review: { previousTitle: "Recorded title", previousDescription: "Recorded Description", previousDocuments: { ...documents, proposal: "Recorded previous proposal" },
        impact: { titleChanged: !!(mask & 1), descriptionChanged: !!(mask & 2), documentsChanged: !!(mask & 4), definitionChanged: !!(mask & 6) } },
    };
    const html = render({ ...proposal, stage: "Ready" });
    assert.match(html, />总览<\/button>/);
    assert.match(html, />描述<\/button>/);
    assert.match(html, />Proposal<\/button>/);
    assert.doesNotMatch(html, />变更<\/button>/);
    assert.match(html, mask & 6 ? /变更回到 Running/ : /仅标题实际变化/);
    assert.doesNotMatch(html, /<textarea\b|<input(?![^>]*\bdisabled\b)/);
  }
});

test("revision review distinguishes replacing, removing and retaining pinned originals", () => {
  const previous = { original: { version: "v1", manifest: "one" }, requirements: ["原验收项"] };
  const next = { original: { version: "v2", manifest: "two" }, requirements: ["新验收项"] };
  const review = {
    previousDocuments: { ...documents, references: [previous] },
    impact: { titleChanged: false, descriptionChanged: false, documentsChanged: true, definitionChanged: true },
  };
  const read = (references: typeof previous[]) => renderToStaticMarkup(createElement(InteractionDescription, {
    request: request({ documents: { ...documents, references }, review }), locale: "zh-CN",
  }));
  const replaced = read([next]);
  assert.match(replaced, /修订前的定稿与验收范围.*原验收项.*修订后的定稿与验收范围.*新验收项/s);
  assert.doesNotMatch(replaced, /移除全部定稿引用/);
  assert.match(read([]), /原验收项.*本次修订将移除全部定稿引用/s);
  const titleOnly = renderToStaticMarkup(createElement(InteractionDescription, {
    request: request({ title: "New title", review: { previousTitle: "Old title", previousDocuments: review.previousDocuments,
      impact: { titleChanged: true, descriptionChanged: false, documentsChanged: false, definitionChanged: false } } }),
    locale: "zh-CN",
  }));
  assert.doesNotMatch(titleOnly, /移除全部定稿引用/);
});

test("no actual change only reports that this revision has none", () => {
  const documents = { proposal: "Same", design: "Same", tasks: "Same", specs: [] };
  const html = render({ documents, review: { previousDocuments: documents,
    impact: { titleChanged: false, descriptionChanged: false, documentsChanged: false, definitionChanged: false } } });
  assert.match(html, /本次无实际修改/);
  assert.doesNotMatch(html, /采纳后的实际影响|查看差异|回到 Running/);
});

test("only a title change shows old and new values without per-item preserved notes", () => {
  const html = render({ title: "New title", review: { previousTitle: "Old title",
    impact: { titleChanged: true, descriptionChanged: false, documentsChanged: false, definitionChanged: false } } });
  assert.match(html, /Old title/);
  assert.match(html, /New title/);
  assert.match(html, /仅标题实际变化/);
  assert.doesNotMatch(html, /查看差异|未提供描述|保留已确认的方案/);
});

test("actual impact comes from Core even when supplied body values are unchanged", () => {
  const html = render({ title: "New title", description: "Same", documents,
    review: { previousTitle: "Old title", previousDescription: "Same", previousDocuments: documents,
      impact: { titleChanged: true, descriptionChanged: false, documentsChanged: false, definitionChanged: false } } });
  assert.match(html, /仅标题实际变化/);
  assert.doesNotMatch(html, /回到 Running/);
});

test("delivery impact reads the Core definitionChanged field without recombining field diagnostics", () => {
  for (const definitionChanged of [false, true]) {
    const html = render({ stage: "Ready", description: "Proposed Description", review: { previousDescription: "Recorded Description",
      impact: { titleChanged: false, descriptionChanged: true, documentsChanged: false, definitionChanged } } });
    if (definitionChanged) {
      assert.match(html, /采纳后更新 Definition，变更回到 Running/);
      assert.match(html, /保留原方案文档和验收项/);
    } else {
      assert.doesNotMatch(html, /采纳后更新冻结 Definition|回到 Running/);
    }
    assert.doesNotMatch(html, /重新派生要求|更新冻结 Definition 与要求/);
  }
});

test("Draft impact uses saved basis and remains Draft", () => {
  const html = render({ stage: "Draft", description: "New", review: { previousDescription: "Saved",
    impact: { titleChanged: false, descriptionChanged: true, documentsChanged: false, definitionChanged: true } } });
  assert.match(html, /保留原方案文档和验收项/);
  assert.match(html, /变更保持 Draft/);
  assert.doesNotMatch(html, /更新冻结 Definition|回到 Running/);
});

test("processed revision displays the original command result stage", () => {
  const html = render({ resultStage: "Draft", description: "New", review: { previousDescription: "Saved",
    impact: { titleChanged: false, descriptionChanged: true, documentsChanged: false, definitionChanged: true } } });
  assert.match(html, /原确认命令的结果阶段：Draft/);
  assert.doesNotMatch(html, /采纳后更新冻结 Definition/);
});

test("a recorded review displays an originally absent OpenSpec", () => {
  const proposal: DefinitionRevisionProposal = { documents, review: {
    impact: { titleChanged: false, descriptionChanged: false, documentsChanged: true, definitionChanged: true },
  } };
  for (const locale of ["zh-CN", "en-US"] as const) {
    const html = render(proposal, locale);
    assert.match(html, locale === "zh-CN" ? /此前没有保存方案文档/ : /There were no saved plan documents/);
    assert.match(html, locale === "zh-CN" ? /验收项会按修订后的方案重新提取/ : /Requirements will be taken from the revised plan/);
    assert.doesNotMatch(html, /历史信息缺失|未记录|Historical information is missing|were not recorded/);
  }
});

test("Detail, Session and read-only history share recorded before values independently of the latest Change", () => {
  const proposal = { title: "New title", review: { previousTitle: "Recorded title", impact: { titleChanged: true, descriptionChanged: false, documentsChanged: false, definitionChanged: false } } };
  const description = renderToStaticMarkup(createElement(InteractionDescription, { request: request(proposal), locale: "zh-CN" }));
  assert.match(description, /New title/);
  const change = { id: "c", stage: "Ready", title: "Latest unrelated title", description: "Latest unrelated Description",
    definitionRevision: { revision: 7, baseFrozenRevision: 4, approved: false, proposal } } as Change;
  const detail = renderToStaticMarkup(createElement(DefinitionRevisionPanel, { change, locale: "zh-CN", t: locales["zh-CN"], mode: "confirm" }));
  assert.match(detail, /无法读取此提案的精确内容/);
  assert.doesNotMatch(detail, /<button(?![^>]*disabled)[^>]*>(?:同意并应用这份修订|确认采纳)<\/button>/);
  assert.doesNotMatch(detail, /Latest unrelated|编辑描述/);
  const history = renderToStaticMarkup(createElement(InteractionHistory, { request: { ...request(proposal), processed: true, historyText: "已拒绝" }, locale: "zh-CN" }));
  assert.match(history, /仅标题实际变化/);
  assert.match(history, /已拒绝/);
  assert.doesNotMatch(history, /<button(?![^>]*role="tab")|<input|<textarea/);
  const event: HistoryEvent = { eventId: "history", projectId: "p", changeId: "c", sequence: 1, kind: "definitionRevisionRecorded", schemaVersion: 1,
    source: { kind: "definitionRevisionRecorded" }, occurredAtMs: 1, recordedAtMs: 1, historyVersion: 1, applicability: "historical",
    data: { kind: "definitionRevisionRecorded", pending: change.definitionRevision } };
  const eventHistory = renderToStaticMarkup(createElement(HistoryEventContent, { event, locale: "zh-CN", onRetry: () => {} }));
  assert.match(eventHistory, /仅标题实际变化/);
  assert.doesNotMatch(eventHistory, /<button(?![^>]*role="tab")|<input|<textarea/);
  assert.equal(renderToStaticMarkup(createElement(DefinitionRevisionPanel, { change, t: locales["zh-CN"], mode: "edit" })), "");
});



test("definition current mode shows only authoritative content and the Running edit entry", () => {
  const proposal = { description: "Proposed target", actionable: true, unavailableReason: null };
  const change = { id: "c", projectId: "p", stage: "Running", revision: 4, title: "Current",
    description: "Current authoritative description",
    definitionRevision: { revision: 3, baseFrozenRevision: 2, approved: false, proposal } } as unknown as Change;
  const html = renderToStaticMarkup(createElement(DefinitionRevisionPanel, { change, locale: "zh-CN", t: locales["zh-CN"], mode: "current", inlineDescription: true }));
  assert.match(html, /Current authoritative description/);
  assert.match(html, /编辑描述/);
  assert.doesNotMatch(html, /definitionProposal|确认采纳/);
});
});

describe("external workflow file reading", () => {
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
  const proposal: DefinitionRevisionProposal = {
    documents,
    review: {
      previousDocuments,
      impact: { titleChanged: false, descriptionChanged: false, documentsChanged: true, definitionChanged: true },
    },
  };
  const renderExternal = () => renderToStaticMarkup(createElement(DefinitionRevisionContent, { proposal, locale: "zh-CN" }));

  test("the reader lists submitted files by relative path instead of the built-in document tabs", () => {
    const html = renderExternal();
    for (const path of ["review.md", "notes.md", "specs/admission/spec.md"]) assert.ok(html.includes(path), path);
    for (const label of [">Proposal<", ">Specs<", ">Design<", ">Tasks<", "提案说明与影响"]) {
      assert.ok(!html.includes(label), label);
    }
    assert.match(html, /方案文件/);
  });

  test("a file comparison is addressed by the same relative path and shows removed content", () => {
    const removed = proposal.review!.previousDocuments!.files![1]!;
    const comparison = compareMarkdown(removed.content, undefined);
    assert.equal(comparison.status, "removed");
    assert.equal(comparison.before, removed.content);
    assert.equal(comparison.proposed, undefined);
  });
});
