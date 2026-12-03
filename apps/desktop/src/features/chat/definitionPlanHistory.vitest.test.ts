import assert from "node:assert/strict";
import { test } from "vitest";
import type { DefinitionReview } from "../../lib/definitionReview";
import { activeDefinitionPlans } from "./definitionPlanHistory";
import { planRecord } from "./definitionPlanTestFixtures";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { clearDefinitionDraft, editDefinitionDraft, readDefinitionDraft } from "../../state/workspace/definitionState";

const review: DefinitionReview = { version: 1, locale: "zh-CN", title: "原方案", description: "原说明",
  documents: { proposal: "提案", design: "设计", tasks: "任务", specs: [] } };
const revised = { ...review, title: "修订方案", description: "修订说明" };
test("a saved Project version stays open to revision and its successor becomes current", () => {
  const saved = planRecord("plan", "one", { review, currentProposalEventId: null, versionConfirmed: true });
  const [confirmed] = activeDefinitionPlans([saved]);
  assert.equal(confirmed?.content?.current, false);
  assert.equal(confirmed?.content?.readOnly, false);

  const [next] = activeDefinitionPlans([{
    ...saved, review: revised, latestProposalEventId: "two", currentProposalEventId: "two", versionConfirmed: false,
  }]);
  assert.equal(next?.record.planId, "plan");
  assert.equal(next?.content?.proposalEventId, "two");
  assert.equal(next?.content?.current, true);
});

test("window-owned revision drafts remain bound across close/session changes and late settlement", () => {
  const owner = createWorkspaceStore();
  const first = "project:session:one", second = "project:session:two", foreign = "project:other:one";
  editDefinitionDraft(owner, first, { content: "原意见", customizing: true });
  const revision = readDefinitionDraft(owner, first)!.revision;
  editDefinitionDraft(owner, second, { content: "新稿意见" });
  editDefinitionDraft(owner, foreign, { content: "其他会话意见" });
  editDefinitionDraft(owner, first, { content: "提交期间继续编辑" });
  clearDefinitionDraft(owner, first, revision);
  assert.equal(readDefinitionDraft(owner, first)?.content, "提交期间继续编辑");
  assert.equal(readDefinitionDraft(owner, second)?.content, "新稿意见");
  assert.equal(readDefinitionDraft(owner, foreign)?.content, "其他会话意见");
  clearDefinitionDraft(owner, first, readDefinitionDraft(owner, first)!.revision);
  assert.equal(readDefinitionDraft(owner, first), undefined);
});
