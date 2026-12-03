import assert from "node:assert/strict";
import { test } from "vitest";
import { projectGuideCards } from "../../../apps/desktop/src/features/projects/guideProjection.ts";

test("one card preserves accepted content while a newer proposal remains reviewable", () => {
  const base = {id:"guide:1",projectId:"p",revision:1,title:"Current",body:"Known instructions",status:"accepted" as const,source:"humanGuided" as const};
  const draft = {...base,revision:2,title:"Pending",body:"New instructions",status:"draft" as const};
  const cards=projectGuideCards([draft,base]);
  assert.equal(cards.length,1);
  const card = cards[0];
  assert.ok(card);
  assert.equal(card.current,base);
  assert.equal(card.pending,draft);
  assert.equal(card.isNew,false);
  const published={...draft,status:"accepted" as const};
  const publishedCard = projectGuideCards([base,draft,published])[0];
  const settledCard = projectGuideCards([base,published])[0];
  assert.ok(publishedCard && settledCard);
  assert.equal(publishedCard.current,published);
  assert.equal(settledCard.pending,undefined);
});

test("only new Agent drafts qualify for arrival highlighting", () => {
  const base={id:"g",projectId:"p",revision:1,title:"New",body:"Instructions",status:"draft" as const,source:"agentDiscovered" as const};
  const agent = projectGuideCards([base])[0];
  const human = projectGuideCards([{...base,source:"humanGuided"}])[0];
  const accepted = projectGuideCards([{...base,status:"accepted"}])[0];
  assert.ok(agent && human && accepted);
  assert.equal(agent.isNew,true);
  assert.equal(human.isNew,false);
  assert.equal(accepted.isNew,false);
});
