import { expect, test } from "vitest";
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";
import { parseMarkdown } from "./markdownParser";
const require = createRequire(import.meta.url);
const gfmRequire = createRequire(require.resolve("remark-gfm"));
const rehypeRequire = createRequire(
  createRequire(require.resolve("react-markdown")).resolve("remark-rehype"),
);
const load = (r: NodeJS.Require, name: string) =>
  import(pathToFileURL(r.resolve(name)).href);
async function oracle(source: string) {
  const [{ fromMarkdown }, { gfm }, { gfmFromMarkdown }, { toHast }] =
    await Promise.all([
      load(require, "mdast-util-from-markdown"),
      load(gfmRequire, "micromark-extension-gfm"),
      load(gfmRequire, "mdast-util-gfm"),
      load(rehypeRequire, "mdast-util-to-hast"),
    ]);
  return toHast(
    fromMarkdown(source, {
      extensions: [gfm()],
      mdastExtensions: [gfmFromMarkdown()],
    }),
    { allowDangerousHtml: true },
  );
}
test("the worker parser preserves CommonMark and GFM semantics", async () => {
  const plain = "`" + "a".repeat(199999);
  const close = plain.slice(0, 150000) + "`" + plain.slice(150001);
  const fixtures = [
    "unicode[^𐐀Σ]\n\n[^𐐀Σ]: footnote",
    plain,
    close,
    "word ".repeat(40000),
    "[first][r]\n\n" +
      "filler\n\n".repeat(1000) +
      "> [r]: https://example.com/first\n\n[r]: https://example.com/second",
    "> [r]: /first\n\n- [r]: /second\n\n[r]\n\n[^f]: **footnote**\n\nref[^f]\n\n| a | b |\n| :- | -: |\n| x \\| y | `a|b` |\n\n- [x] done\n- [ ] todo",
    "www.example.com https://example.com/path... a+b@example.com\n\n&amp; &#123; \\* ~~delete~~",
    "\uFEFF# Title\r\n\r\n- one\n\tcontinued\n\n```js\na\0b\n```",
    "[ΟΣ][ΟΣ]\n\n[ΟΣ]: https://example.com\n\n<javascript:alert(1)>",
  ];
  for (const source of fixtures)
    expect(parseMarkdown(source)).toEqual(await oracle(source));
});
