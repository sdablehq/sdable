import { expect, test } from "vitest";
import { scanMarkdownBlocks } from "./markdownBlocks";
import {
  prepareMarkdownBlocks,
  type MarkdownScanSnapshot,
} from "./markdownBlockRows";

function initial(source: string): MarkdownScanSnapshot {
  const scan = scanMarkdownBlocks(undefined, source);
  return {
    text: source,
    blockCount: scan.blocks.length,
    ...prepareMarkdownBlocks(scan, undefined, false),
    fallback: scan.fallback,
    reason: scan.reason,
  };
}

test("a fixed tail update does not revisit completed block metadata or change its identity", () => {
  for (const count of [10, 1000]) {
    const prefix = "completed paragraph\n\n".repeat(count);
    const before = initial(prefix + "tail");
    const update = prepareMarkdownBlocks(
      scanMarkdownBlocks(undefined, prefix + "tail appended"),
      before,
      true,
    );
    expect(update.rows).toBe(before.rows);
    expect(update.tail?.source).toBe("tail appended");
    expect(update.tail?.key).toBe(before.tail?.key);
    expect(update.tail?.identity).not.toBe(before.tail?.identity);
    expect(before.tail?.source).toBe("tail");
  }
});

test("committing the tail and replacing earlier content preserve exact blocks and occurrences", () => {
  const before = initial("first\n\nrepeat\n\nrepeat\n\ntail");
  const committed = prepareMarkdownBlocks(
    scanMarkdownBlocks(undefined, before.text + "\n\nnext"),
    before,
    true,
  );
  expect(committed.rows.map((row) => row.source)).toEqual([
    "first",
    "repeat",
    "repeat",
    "tail",
  ]);
  expect(committed.rows[3]).toBe(before.tail);
  const after = { ...before, ...committed, blockCount: committed.rows.length };
  const replaced = prepareMarkdownBlocks(
    scanMarkdownBlocks(
      undefined,
      "changed\n\nrepeat\n\nrepeat\n\ntail\n\nnext",
    ),
    after,
    false,
  );
  expect(replaced.rows.slice(1)).toEqual(committed.rows.slice(1));
  expect(replaced.rows[1]!.key).not.toBe(replaced.rows[2]!.key);
  expect(replaced.tail).toBe(committed.tail);
});

test("an append and a semantic fallback leave the readable snapshot intact", () => {
  const before = initial("completed\n\n".repeat(3000) + "tail");
  prepareMarkdownBlocks(
    scanMarkdownBlocks(undefined, before.text + "\n\nnext"),
    before,
    true,
  );
  expect(before.rows).toHaveLength(3000);
  expect(before.tail?.source).toBe("tail");
  const fallback = prepareMarkdownBlocks(
    scanMarkdownBlocks(undefined, "[ref]: /target"),
    before,
    false,
  );
  expect(fallback).toEqual({ rows: [], tail: null });
});

test("replacing a large repeated body preserves each occurrence and same-length distinct content", () => {
  const before = initial(
    "aa\n\n" + "repeat\n\n".repeat(12000) + "bb\n\ncc\n\ntail",
  );
  const scan = scanMarkdownBlocks(undefined, before.text.replace(/^aa/, "zz"));
  const after = prepareMarkdownBlocks(scan, before, false);
  expect(after.rows[0]?.source).toBe("zz");
  expect(after.rows.slice(1)).toEqual(before.rows.slice(1));
  expect(new Set(after.rows.map((row) => row.key)).size).toBe(
    after.rows.length,
  );
});
