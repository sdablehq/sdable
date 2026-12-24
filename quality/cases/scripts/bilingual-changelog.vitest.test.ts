import assert from "node:assert/strict";
import { test } from "vitest";
import { bilingualChangelogErrors, prependChangelogSection } from "../../../tooling/build/src/release/changelog.ts";
import { idempotentChangelogUpdate } from "../../../tooling/build/src/release/updates.ts";

const version = "1.2.3";
const notes = "### English\n\n- Keep `locale` on 1.0.0.\n\n### 简体中文\n\n- 在 1.0.0 保留 `locale`。";
const history = "## 1.0.0\n\nPrevious release\n";

test("automatic and manual candidates promote reviewed translations once and keep history", () => {
  const update = idempotentChangelogUpdate({
    path: "apps/desktop/CHANGELOG.md",
    updater: { updateContent: () => "generated" },
  }, version).updater;
  const initial = `# Changes\n\n## Unreleased\n\n${notes}\n\n${history}`;
  const finalized = initial.replace("Unreleased", version);
  assert.equal(update.updateContent(initial), finalized);
  assert.equal(update.updateContent(finalized), finalized);
  assert.equal(prependChangelogSection(initial, version, []), finalized);
  assert.equal(update.updateContent(history), "generated");
  assert.deepEqual(bilingualChangelogErrors(finalized, version), []);
  assert.deepEqual(bilingualChangelogErrors(finalized.replaceAll("\n", "\r\n"), version), []);
});

test("an older translation cannot hide missing, reordered, duplicate or inconsistent notes", () => {
  for (const invalid of [
    "### English\n\n- Missing translation",
    notes.replace("English", "简体中文"),
    notes.replace(/- 在.*$/, ""),
    notes.replace("Keep", "Drop").replace("locale", "language"),
    notes.replace("1.0.0", "1.1.0"),
    notes + "\n- 多一条",
    notes + "\n### English\n\nDuplicate",
    notes + "\n## 1.2.3\n\n" + notes,
  ]) {
    assert.ok(bilingualChangelogErrors(`## ${version}\n\n${invalid}\n\n## 1.0.0\n\n${notes}`, version).length, invalid);
  }
});
