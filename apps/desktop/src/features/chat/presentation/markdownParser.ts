import { fromMarkdown } from "mdast-util-from-markdown";
import { gfm } from "micromark-extension-gfm";
import { gfmFromMarkdown } from "mdast-util-gfm";
import { toHast } from "mdast-util-to-hast";
import { expandMarkdownDocumentFences } from "../../../lib/markdown";
import type { MarkdownAst } from "./markdownAst";

export function parseMarkdown(source: string): MarkdownAst {
  return toHast(
    fromMarkdown(expandMarkdownDocumentFences(source), {
      extensions: [gfm()],
      mdastExtensions: [gfmFromMarkdown()],
    }),
    { allowDangerousHtml: true },
  );
}
