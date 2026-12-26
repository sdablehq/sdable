import assert from "node:assert/strict";
import { test } from "vitest";
import { releaseChangelogErrors } from "../../../tooling/build/src/release/changelog.ts";
import { prepareNotesUpdate, type ReleaseNotesGenerator } from "../../../tooling/build/src/release/release-notes.ts";
import { renderAppDraftBody, withComparison } from "../../../tooling/build/src/release/release-body.ts";
import { localizedNotes } from "../../../apps/desktop/src/features/settings/updatePreferences.ts";
import { bilingualChangelogErrors, prependChangelogSection } from "../../../tooling/build/src/release/changelog.ts";
import { idempotentChangelogUpdate } from "../../../tooling/build/src/release/updates.ts";

const version = "1.2.3";
const notes = "### English\n\n- Keep `locale` on 1.0.0.\n\n### 简体中文\n\n- 在 1.0.0 保留 `locale`。";
const history = "## 1.0.0\n\nPrevious release\n";

const generateCandidate = async (entries: string[], generate?: ReleaseNotesGenerator, targetContent = history) => {
  const update = await prepareNotesUpdate({
    product: "app", version, targetContent, generate,
    update: { path: "apps/desktop/CHANGELOG.md", updater: {
      updateContent: content => prependChangelogSection(content, version, entries),
    } },
  });
  return update.updater.updateContent("## 1.1.0\n\nobsolete candidate");
};

test("manual backfills filter internal work and cannot publish empty boilerplate", async () => {
  const result = await generateCandidate(["fix: save drafts", "chore: maintenance", "feat!: remove obsolete format"]);
  assert.match(result, /#### Important Notes\n\n- remove obsolete format/);
  assert.match(result, /#### Bug Fixes\n\n- save drafts/);
  assert.doesNotMatch(result, /待审提交|maintenance|obsolete candidate/);
  assert.deepEqual(releaseChangelogErrors(result, version), []);
  assert.ok(releaseChangelogErrors(await generateCandidate(["test: internal"]), version).length);
  assert.ok(releaseChangelogErrors(result.replace("### English", "### Other"), version).length);
  assert.ok(releaseChangelogErrors(result.replace("### English", "### English\n\n### 简体中文"), version).length);
  assert.equal(localizedNotes(result.split("## 1.0.0")[0]!, "zh-CN").startsWith("Important Notes"), true);
});

test("a generator may group sources and translate, but cannot drop or invent entries", async () => {
  const entries = ["fix: keep key", "fix: save key"];
  const result = await generateCandidate(entries, async ({ sources }) => ({
    highlights: { en: "Better key storage.", zh: "改进密钥保存。" },
    changes: [{ category: "fix", sources: sources.map(source => source.id), en: "Save keys.", zh: "保存密钥。" }],
  }));
  assert.deepEqual(bilingualChangelogErrors(result, version), []);
  assert.match(result, /#### 问题修复\n\n- 保存密钥。/);
  assert.match(localizedNotes(result, "zh-CN"), /^改进密钥保存/);
  await assert.rejects(generateCandidate(entries, async () => ({
    changes: [{ category: "fix", sources: ["invented"], en: "Something else" }],
  })), /来源/);
  await assert.rejects(generateCandidate(entries, async ({ sources }) => ({
    changes: [{ category: "fix", sources: [sources[0]!.id], en: "One change" }],
  })), /未覆盖/);
  await assert.rejects(generateCandidate(entries, async ({ sources }) => ({
    changes: sources.map(({ id }, i) => ({ category: "fix", sources: [id], en: "Keep keys", ...(i ? { zh: "改进" } : {}) })),
  })), /完整/);
  const reviewed = "## Unreleased\n\n" + notes + "\n\n" + history;
  const kept = await generateCandidate(entries, async () => { throw new Error("must not regenerate"); }, reviewed);
  assert.equal(kept, reviewed.replace("Unreleased", version));
});

test("published copy links the right release without exposing the machine or CI record", async () => {
  const input = { version, assetName: "Sdable_1.2.3_aarch64.dmg", commit: "a".repeat(40),
    sha256: "d".repeat(64), runUrl: "Local build · 本机构建 (Apple Silicon, private time)" };
  const body = renderAppDraftBody({ ...input, notes: withComparison("## 1.2.3\n\n" + notes, version, "1.0.0") });
  assert.match(body, /\[简体中文\]\(#简体中文\)/);
  assert.match(body, /compare\/v1\.0\.0\.\.\.v1\.2\.3/);
  assert.match(body, /releases\/download\/v1\.2\.3\/Sdable_1\.2\.3_aarch64.dmg/);
  assert.doesNotMatch(body, /Local build|本机构建|private time|## 1\.2\.3/);
  assert.ok(body.indexOf("Keep") < body.indexOf("Installation"));
  assert.match(body, /打开 1\.2\.3 DMG/);
  assert.doesNotMatch(body, /0\.2\.3/);
  assert.ok(body.indexOf("<details>") < body.indexOf("SHA-256"));
  assert.ok(body.includes(input.commit) && body.includes(input.sha256));
  const english = renderAppDraftBody({ ...input, notes: "## 1.2.3\n\n### English\n\n#### Bug Fixes\n\n- Save keys." });
  assert.match(english, /### 🐛 Bug Fixes/);
  assert.doesNotMatch(english, /#简体中文|#english|\/compare\//);
});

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
