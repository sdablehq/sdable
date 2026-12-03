import assert from "node:assert/strict";
import { test } from "vitest";
import type { DefinitionQualification } from "../../../types/session";
import { applyDefinitionQualification, qualificationKey } from "./definitionMaterials";

import { planRecord } from "../../chat/definitionPlanTestFixtures";
const material = planRecord("plan", "proposal:1", { fingerprint: "fingerprint:1" });
const qualification = (state: DefinitionQualification["state"], reason: string | null = null): DefinitionQualification => ({
  proposalEventId: "proposal:1", fingerprint: "fingerprint:1", state, reason, basis: "basis:1",
  diagnostics: state === "unavailable" ? [{ message: "target changed" }] : [],
});

test("exact text is published before and independently of target qualification", () => {
  const checking = applyDefinitionQualification([material], { proposalEventId: "proposal:1", fingerprint: "fingerprint:1",
    state: "checking", reason: null, basis: null, diagnostics: [] }, true);

  assert.equal(checking[0]!.reviewReason, "qualification-checking");
  assert.equal(checking[0]!.qualificationStale, true);

  const eligible = applyDefinitionQualification([material], qualification("eligible"), false);

  assert.equal(eligible[0]!.reviewReason, null);
  assert.equal(eligible[0]!.qualificationStale, false);
});

test("a changed target is readable but cannot confirm and keeps its real diagnostic", () => {
  const unavailable = applyDefinitionQualification([material], qualification("unavailable", "target-conflict"), false);

  assert.equal(unavailable[0]!.reviewReason, "target-conflict");
  assert.equal(unavailable[0]!.diagnostics?.length, 1);
});

test("qualification cache keys include the exact proposal fingerprint and target basis", () => {
  assert.equal(qualificationKey("proposal:1", "fingerprint:1"), "proposal:1\u0000fingerprint:1\u0000");
  assert.equal(qualificationKey("proposal:1", null), null);
  assert.notEqual(qualificationKey("proposal:1", "a"), qualificationKey("proposal:1", "b"));
  assert.notEqual(qualificationKey("proposal:1", "fingerprint:1", "draft:Draft:1"), qualificationKey("proposal:1", "fingerprint:1", "draft:Draft:2"));
});
