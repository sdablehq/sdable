import assert from "node:assert/strict";
import { test } from "vitest";
import { compareMarkdown, markdownBlocks } from "./definitionRevisionDiff";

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
