import { expect, test } from "vitest";
import { executeMarkdown } from "./markdownExecution";
import { renderMarkdown } from "./markdownResult";
import { LatestMarkdown } from "./markdownLatest";
import {
  markdownColumnCount,
  markdownNodeLanguage,
  markdownOrderedValue,
  markdownRetainedBytes,
} from "./markdownMetadata";
import type { MarkdownAst } from "./markdownAst";
function nodes(tree: MarkdownAst): MarkdownAst[] {
  return [tree, ...(tree.children ?? []).flatMap(nodes)];
}
test("real Worker preserves rich semantics and serializable metadata while the page remains responsive", async () => {
  const source =
    "[reference][r]\n\n" +
    "long paragraph ".repeat(20000) +
    "\n\n[r]: https://example.com\n\n7. first\n8. second\n\n```ts\nconst value = 1;\n```\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n[unsafe](javascript:alert%281%29)\n\n<script>alert(1)</script>";
  let ticks = 0;
  const heartbeat = setInterval(() => {
    ticks++;
  }, 0);
  let tree: MarkdownAst;
  try {
    tree = await executeMarkdown(source, new AbortController().signal);
  } finally {
    clearInterval(heartbeat);
  }
  expect(ticks).toBeGreaterThan(0);
  expect(tree).toEqual(renderMarkdown(source));
  const all = nodes(tree);
  expect(all.some((node) => node.type === "raw")).toBe(false);
  expect(
    all.find(
      (node) => node.tagName === "a" && node.children?.[0]?.value === "unsafe",
    )?.properties?.href,
  ).toBe("");
  expect(
    markdownNodeLanguage(all.find((node) => node.tagName === "code")),
  ).toBe("ts");
  expect(
    all.filter((node) => node.tagName === "li").map(markdownOrderedValue),
  ).toEqual([7, 8]);
  expect(
    all.filter((node) => node.tagName === "tr").map(markdownColumnCount),
  ).toEqual([2, 2]);
  expect(markdownRetainedBytes(tree)).toBeGreaterThan(source.length);
});
test("real Worker catches up to a continuous append without replaying intermediate snapshots", async () => {
  const owner = new LatestMarkdown<MarkdownAst>();
  const sources: string[] = [],
    published: MarkdownAst[] = [];
  const first = "word ".repeat(40000);
  const final = first + "**final**";
  let resolve!: () => void;
  let reject!: (error: unknown) => void;
  const complete = new Promise<void>((yes, no) => {
    resolve = yes;
    reject = no;
  });
  let started!: () => void;
  const firstStarted = new Promise<void>(resolve => { started = resolve; });
  const submit = (source: string) =>
    owner.submit({
      source,
      run(signal) {
        sources.push(source);
        started();
        return executeMarkdown(source, signal);
      },
      done(tree) {
        published.push(tree);
        if (source === final) resolve();
      },
      failed: reject,
    });
  submit(first);
  await firstStarted;
  for (let i = 1; i < 100; i++)
    submit(first + "**final**".slice(0, Math.min(8, i)));
  submit(final);
  try {
    await complete;
  } finally {
    owner.dispose();
  }
  expect(sources).toEqual([first, final]);
  expect(published).toHaveLength(2);
  expect(published[1]).toEqual(renderMarkdown(final));
});
