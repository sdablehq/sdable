import assert from "node:assert/strict";
import { test } from "vitest";
import { changedRange, compareMarkdown, markdownBlocks } from "./definitionRevisionDiff";

test("readable blocks keep headings, list items, code and tables apart", () => {
  const blocks = markdownBlocks("## Why\n\nParagraph.\n\n- first\n- second\n\n```ts\nconst value = 1;\n```\n\n| a | b |\n| - | - |\n| 1 | 2 |");
  assert.deepEqual(blocks.map(block => block.type), ["heading", "paragraph", "listItem", "listItem", "code", "paragraph"]);
  assert.equal(blocks[2]!.source, "- first");
  assert.match(blocks[4]!.source, /```ts/);
});

test("one changed paragraph becomes a paired modification instead of unrelated rows", () => {
  const comparison = compareMarkdown("## Why\n\nOld reason.\n\n## Impact\n\nUnchanged.", "## Why\n\nNew reason.\n\n## Impact\n\nUnchanged.");
  assert.equal(comparison.status, "changed");
  assert.deepEqual(comparison.rows.map(row => row.change), ["same", "modified", "same", "same"]);
  assert.equal(comparison.rows[1]!.before?.source, "Old reason.");
  assert.equal(comparison.rows[1]!.proposed?.source, "New reason.");
});

test("added and removed blocks keep an explicit empty side", () => {
  const added = compareMarkdown("- keep\n", "- keep\n- new");
  assert.equal(added.status, "changed");
  assert.deepEqual(added.rows.map(row => row.change), ["same", "added"]);
  assert.equal(added.rows[1]!.before, null);
  const removed = compareMarkdown("- keep\n- gone", "- keep");
  assert.deepEqual(removed.rows.map(row => row.change), ["same", "removed"]);
  assert.equal(removed.rows[1]!.proposed, null);
});

test("reordered blocks are reported without losing either side", () => {
  const comparison = compareMarkdown("A\n\nB\n\nC", "C\n\nA\n\nB");
  assert.equal(comparison.status, "changed");
  const before = comparison.rows.flatMap(row => row.before?.source ?? []);
  const proposed = comparison.rows.flatMap(row => row.proposed?.source ?? []);
  assert.deepEqual(before, ["A", "B", "C"]);
  assert.deepEqual(proposed, ["C", "A", "B"]);
});

test("identical content stays unchanged and keeps both complete sources", () => {
  const comparison = compareMarkdown("## Design\n\nText.", "## Design\n\nText.");
  assert.equal(comparison.status, "same");
  assert.ok(comparison.rows.every(row => row.change === "same"));
  assert.equal(comparison.before, "## Design\n\nText.");
  assert.equal(comparison.proposed, "## Design\n\nText.");
});

test("empty and missing regions never invent a comparison side", () => {
  const empty = compareMarkdown(undefined, "");
  assert.equal(empty.status, "same");
  assert.deepEqual(empty.rows, []);
  assert.equal(empty.before, undefined);
  assert.equal(empty.proposed, undefined);
  const added = compareMarkdown(undefined, "Only proposal");
  assert.equal(added.status, "added");
  assert.equal(added.before, undefined);
  const removed = compareMarkdown("Only basis", undefined);
  assert.equal(removed.status, "removed");
  assert.equal(removed.proposed, undefined);
});

test("CRLF and LF inputs compare as the same readable content", () => {
  const comparison = compareMarkdown("## Why\r\n\r\nReason.\r\n", "## Why\n\nReason.\n");
  assert.equal(comparison.status, "same");
});


test("changedRange keeps surrogate pairs intact for emoji and astral changes", () => {
  const emoji = changedRange("Hi 😀!", "Hi 😁!");
  assert.deepEqual(emoji.before, [3, 5]);
  assert.deepEqual(emoji.proposed, [3, 5]);
  assert.equal("Hi 😀!".slice(...emoji.before!), "😀");
  assert.equal("Hi 😁!".slice(...emoji.proposed!), "😁");

  const afterEmoji = changedRange("😀abc", "😀abd");
  assert.equal("😀abc".slice(...afterEmoji.before!), "c");
  assert.equal("😀abd".slice(...afterEmoji.proposed!), "d");

  const wholeEmoji = changedRange("😀", "😁");
  assert.deepEqual(wholeEmoji.before, [0, 2]);
  assert.deepEqual(wholeEmoji.proposed, [0, 2]);

  const astral = changedRange("x𝕏y", "x𝕐y");
  assert.equal("x𝕏y".slice(...astral.before!), "𝕏");
  assert.equal("x𝕐y".slice(...astral.proposed!), "𝕐");

  const markdown = compareMarkdown("Hi 😀 tail.", "Hi 😁 tail.");
  const changed = markdown.lines.find(line => line.change === "modified")!;
  assert.equal(changed.beforeText!.slice(...changed.beforeRange!), "😀");
  assert.equal(changed.proposedText!.slice(...changed.proposedRange!), "😁");
  assert.ok(!markdown.lines.some(line => line.beforeText?.includes("\uFFFD") || line.proposedText?.includes("\uFFFD")));
});


test("nested list and blockquote code blocks keep per-line code flags", () => {
  const content = "- item\n\n  ```ts\n  const WHEN = 1;\n  - [ ] list example\n  ```\n\n> quote\n>\n> ```ts\n> const MUST = 2;\n> - [ ] quote example\n> ```";
  const comparison = compareMarkdown(content.replace("WHEN = 1", "WHEN = 0"), content);
  for (const expected of ["const WHEN = 1;", "const MUST = 2;", "- [ ] list example", "- [ ] quote example"]) {
    const line = comparison.lines.find(item => item.proposedText?.includes(expected))!;
    assert.ok(line, expected);
    assert.equal(line.proposedCode, true, expected);
  }
  const text = comparison.lines.find(item => item.proposedText === "- item")!;
  assert.equal(text.proposedCode, false);
});
