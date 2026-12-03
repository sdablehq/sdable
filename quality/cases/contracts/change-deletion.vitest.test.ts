import assert from "node:assert/strict";
import { test } from "vitest";
import { changeDeletionCopy } from "../../../apps/desktop/src/features/projects/changeDeletionCopy.ts";
import { zhCN } from "../../../apps/desktop/src/i18n/locales/zh-CN.ts";
import { enUS } from "../../../apps/desktop/src/i18n/locales/en-US.ts";



test("bilingual deletion copy retains the plan and permanent removal warns clearly", () => {
  for (const t of [zhCN, enUS]) {
    const deletion = changeDeletionCopy(t, false);
    const removal = changeDeletionCopy(t, true);
    assert.notEqual(deletion.deleteChangeDescription, removal.deleteChangeDescription);
    for (const copy of [deletion, removal]) {
      assert.doesNotMatch(Object.values(copy).join(" "), /Attempt|Evidence|Candidate|Workspace|ActionExecution/i);
    }
    assert.equal(removal.confirmDeleteChange, t.confirmRemoveChange);
  }
  assert.equal(changeDeletionCopy(zhCN, false).deleteChangeDescription, "将清除所有执行内容及会话，仅保留方案，便于日后重新发起。");
  assert.match(changeDeletionCopy(enUS, true).deleteChangeDescription, /cannot be undone/);
});
