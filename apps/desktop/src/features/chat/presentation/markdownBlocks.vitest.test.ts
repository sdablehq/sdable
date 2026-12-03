import assert from "node:assert/strict";
import { test } from "vitest";
import { markdownWorkMetrics, resetMarkdownWorkMetrics, scanMarkdownBlocks, type MarkdownScan } from "./markdownBlocks.ts";

test("paragraphs commit only at proven blank lines and the tail stays active", () => {
  resetMarkdownWorkMetrics();
  let scan = scanMarkdownBlocks(undefined, "first paragraph\n");
  assert.deepEqual(scan.blocks, []);
  scan = scanMarkdownBlocks(scan, "first paragraph\n\nsecond");
  assert.deepEqual(scan.blocks, ["first paragraph"]);
  assert.equal(scan.tail, "second");
  const appended = markdownWorkMetrics.appendedCharacters;
  scan = scanMarkdownBlocks(scan, "first paragraph\n\nsecond paragraph\n\nthird");
  assert.deepEqual(scan.blocks, ["first paragraph", "second paragraph"]);
  assert.equal(scan.tail, "third");
  assert.equal(markdownWorkMetrics.resumedCharacters, 0);
  assert.ok(markdownWorkMetrics.appendedCharacters - appended > 0);
});

test("appending after the last newline does not split one paragraph", () => {
  let scan = scanMarkdownBlocks(undefined, "one line\n");
  scan = scanMarkdownBlocks(scan, "one line\ntwo");
  assert.deepEqual(scan.blocks, []);
  assert.equal(scan.tail, "one line\ntwo");
  scan = scanMarkdownBlocks(scan, "one line\ntwo\n\n");
  assert.deepEqual(scan.blocks, ["one line\ntwo"]);
});

test("a closed fence commits as one block and its blank lines never split it", () => {
  const text = "before\n\n```ts\nconst a = 1;\n\nconst b = 2;\n```\n\nafter";
  const scan = scanMarkdownBlocks(undefined, text);
  assert.deepEqual(scan.blocks, ["before", "```ts\nconst a = 1;\n\nconst b = 2;\n```"]);
  assert.equal(scan.tail, "after");
  assert.equal(scan.fallback, false);
});

test("an open fence keeps every following blank line in the tail", () => {
  const scan = scanMarkdownBlocks(undefined, "intro\n\n```js\na\n\nb\n");
  assert.deepEqual(scan.blocks, ["intro"]);
  assert.equal(scan.tail, "```js\na\n\nb");
});

test("a list or quote that spans blank lines stays in the tail until it closes", () => {
  let scan = scanMarkdownBlocks(undefined, "- one\n\n  continued\n\n- two\n");
  assert.deepEqual(scan.blocks, []);
  scan = scanMarkdownBlocks(scan, "- one\n\n  continued\n\n- two\n\nplain\n");
  assert.deepEqual(scan.blocks, ["- one\n\n  continued\n\n- two"]);
  assert.equal(scan.tail, "plain");

  const quote = scanMarkdownBlocks(undefined, "> first\n>\n> second\n\nplain\n");
  assert.deepEqual(quote.blocks, ["> first\n>\n> second"]);
});

test("an indented code block keeps its internal blank lines together", () => {
  const scan = scanMarkdownBlocks(undefined, "    first\n\n    second\n\nplain\n");
  assert.deepEqual(scan.blocks, ["    first\n\n    second"]);
  assert.equal(scan.tail, "plain");
});

test("tables and setext headings stay whole in their committed block", () => {
  const scan = scanMarkdownBlocks(undefined, "Title\n===\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\nbody");
  assert.deepEqual(scan.blocks, ["Title\n===", "| a | b |\n| - | - |\n| 1 | 2 |"]);
  assert.equal(scan.tail, "body");
});

test("cross-block definitions and HTML blocks switch the answer to full semantics", () => {
  for (const text of ["a\n\n[x]: https://example.com\n\n[x]",
    "a\n\n[^note]: text\n\nbody",
    "a\n\n<div>\nx\n</div>\n\nb"]) {
    const scan = scanMarkdownBlocks(undefined, text);
    assert.equal(scan.fallback, true, text);
    assert.ok(scan.reason);
  }
});

test("definitions inside list and quote containers still trigger the full fallback", () => {
  for (const text of ["known\n\n> [x]: /url\n\n[foo][x]",
    "known\n\n- [x]: /url\n\n[foo][x]",
    "known\n\n> - [^n]: note\n\nbody",
    "known\n\n   [x]: /url\n\n[foo][x]"]) {
    const scan = scanMarkdownBlocks(undefined, text);
    assert.equal(scan.fallback, true, text);
  }
  const ordinary = scanMarkdownBlocks(undefined, "known\n\n- ordinary item\n\nbody");
  assert.equal(ordinary.fallback, false);
});

test("replacement and truncation reset the scan and can leave fallback", () => {
  const first = scanMarkdownBlocks(undefined, "a\n\n[x]: url\n\nb");
  assert.equal(first.fallback, true);
  const replaced = scanMarkdownBlocks(first, "fresh\n\nbody");
  assert.equal(replaced.fallback, false);
  assert.deepEqual(replaced.blocks, ["fresh"]);
  assert.equal(replaced.tail, "body");
  const truncated = scanMarkdownBlocks(replaced, "fresh");
  assert.deepEqual(truncated.blocks, []);
  assert.equal(truncated.tail, "fresh");
});

test("work grows with appended text, not with the committed prefix", () => {
  resetMarkdownWorkMetrics();
  const paragraph = (index: number) => `Paragraph ${index} with some ordinary words.\n\n`;
  let scan: MarkdownScan | undefined;
  for (let index = 0; index < 200; index += 1) scan = scanMarkdownBlocks(scan, (scan?.text ?? "") + paragraph(index));
  const blocks = scan!.blocks.length;
  const appendedBefore = markdownWorkMetrics.appendedCharacters;
  scan = scanMarkdownBlocks(scan, scan!.text + "tail");
  assert.equal(scan.blocks.length, blocks);
  assert.equal(markdownWorkMetrics.resumedCharacters, 0);
  assert.equal(markdownWorkMetrics.appendedCharacters - appendedBefore, "tail".length);
  assert.equal(markdownWorkMetrics.blocks, blocks);
});

test("a cross-block definition on the unterminated last line forces the whole body", () => {
  const definition = scanMarkdownBlocks(undefined, "see [x]\n\n[x]: https://example.com");
  assert.equal(definition.fallback, true);
  const footnote = scanMarkdownBlocks(undefined, "see [^1]\n\n[^1]: note");
  assert.equal(footnote.fallback, true);
  let grown = scanMarkdownBlocks(undefined, "see [x]\n\n");
  assert.equal(grown.fallback, false);
  assert.equal(grown.blocks.length, 1);
  grown = scanMarkdownBlocks(grown, "see [x]\n\n[x]: https://example.com");
  assert.equal(grown.fallback, true);
  const ordinary = scanMarkdownBlocks(undefined, "see [x]\n\nnot a definition");
  assert.equal(ordinary.fallback, false);
});

test("parsed characters accumulate linearly across a long body", () => {
  resetMarkdownWorkMetrics();
  const paragraph = (index: number) => `Paragraph ${index} with ordinary words.\n\n`;
  let scan: MarkdownScan | undefined = scanMarkdownBlocks(undefined, "");
  let appended = 0;
  for (let index = 0; index < 200; index += 1) {
    const delta = paragraph(index);
    appended += delta.length;
    scan = scanMarkdownBlocks(scan, (scan?.text ?? "") + delta);
    assert.equal(markdownWorkMetrics.appendedCharacters, appended);
  }
  assert.equal(scan!.blocks.length, 200);
  assert.equal(markdownWorkMetrics.resumedCharacters, 0);
});

test("CDATA and DOCTYPE HTML blocks force the whole body", () => {
  const cdata = scanMarkdownBlocks(undefined, "a\n\n<![CDATA[\nx\n\ny\n]]>\n\nb");
  assert.equal(cdata.fallback, true);
  const doctype = scanMarkdownBlocks(undefined, "a\n\n<!DOCTYPE html>\n\nb");
  assert.equal(doctype.fallback, true);
});

test("type-1 HTML start tags are recognized at line end", () => {
  for (const text of ["intro\n\n<script\n\nfoo", "intro\n\n<pre\n\nfoo", "intro\n\n<style\n\nfoo", "intro\n\n<textarea\n\nfoo"]) {
    const scan = scanMarkdownBlocks(undefined, text);
    assert.equal(scan.fallback, true, text);
  }
});

test("multi-line and escaped reference labels force the whole body", () => {
  for (const text of ["a\n\n[foo\nbar]: https://example.com\n\n[foo bar]",
    "a\n\n[foo\\]bar]: https://example.com\n\n[foo\\]bar]"]) {
    const scan = scanMarkdownBlocks(undefined, text);
    assert.equal(scan.fallback, true, text);
  }
});

test("tail-only appends share completed source snapshots without copying the full prefix", () => {
  const initial = scanMarkdownBlocks(undefined, "done\n\n".repeat(12000) + "tail");
  const appended = scanMarkdownBlocks(initial, initial.text + " appended");
  assert.equal(appended.blocks, initial.blocks);
  const committed = scanMarkdownBlocks(appended, appended.text + "\n\nnext");
  assert.notEqual(committed.blocks, initial.blocks);
  assert.equal(initial.blocks.length, 12000);
  assert.equal(committed.blocks.length, 12001);
});
