import { changeDeletionCopy } from "../../../apps/desktop/src/features/projects/changeDeletionCopy.ts";
import assert from "node:assert/strict";
import { test } from "vitest";
import { enUS } from "../../../apps/desktop/src/i18n/locales/en-US.ts";
import { agentIntentCopy } from "../../../apps/desktop/src/i18n/agentIntentCopy.ts";
import { zhCN } from "../../../apps/desktop/src/i18n/locales/zh-CN.ts";

test("a lifecycle action keeps the same name on its trigger, progress and next step", () => {
  for (const copy of [zhCN, enUS]) {
    assert.equal(copy.startChange, copy.actionExecutionTitle("approveAndRun"));
    assert.equal(copy.startChange, copy.actionExecutionNextActionLabel("approveAndRun", "unknown"));
    assert.equal(copy.reviewChange, copy.actionExecutionTitle("defineChange"));
    assert.equal(copy.resumeChange, copy.actionExecutionTitle("resumeChange"));
    assert.equal(copy.settings, copy.settingsTitle);
  }
});

test("Chinese navigation and configuration actions are localized without translating protocol identities", () => {
  assert.match(agentIntentCopy["zh-CN"].title, /\p{Script=Han}/u);
  assert.doesNotMatch(agentIntentCopy["en-US"].title, /\p{Script=Han}/u);
  const localizedKeys = [
    "projectWorkspace", "backToProjects", "board", "backToBoard", "changes",
    "specs", "principles", "scenarioGuide", "settings", "general", "agentConnections",
    "about", "workspaceTitle", "previewTab", "previewLogsTab", "previewCapturesTab",
    "detailStageBook", "detailPlan", "requirements", "startChange", "reworkChange", "acceptChange", "setup", "start", "setupAndStart", "services",
    "ports", "environment", "readiness", "command", "previewBundleDetails", "previewBundleCatalogSource",
  ] as const;
  for (const key of localizedKeys) {
    assert.match(zhCN[key], /\p{Script=Han}/u, `${key} must be localized in Chinese`);
    assert.doesNotMatch(enUS[key], /\p{Script=Han}/u, `${key} must remain English`);
  }
  for (const key of ["agentConnector", "agentCli", "openSpecName", "tcp", "http", "url"] as const) {
    assert.equal(zhCN[key], enUS[key], `${key} is a protocol or product identity`);
  }
});

test("English confirmation identifies the data removed at each stage", () => {
  const removeExecution = changeDeletionCopy(enUS, false);
  assert.match(removeExecution.deleteChangeTitle, /execution data.*keep the plan/i);
  assert.match(removeExecution.deleteChangeDescription, /conversations.*plan will be retained/i);
  const removePlan = changeDeletionCopy(enUS, true);
  assert.match(removePlan.deleteChangeTitle, /permanently remove.*plan/i);
  assert.match(removePlan.deleteChangeDescription, /plan and its record.*cannot be undone/i);
});
