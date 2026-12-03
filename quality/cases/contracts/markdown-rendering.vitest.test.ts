import assert from "node:assert/strict";
import { test } from "vitest";
import { expandMarkdownDocumentFences } from "../../../apps/desktop/src/lib/markdown.ts";

test("expands a fenced Markdown document so its syntax reaches the renderer", () => {
  assert.equal(
    expandMarkdownDocumentFences("前言\n\n```markdown\n## 拟议需求\n\n- **WHEN** 条件成立\n```\n\n结尾"),
    "前言\n\n## 拟议需求\n\n- **WHEN** 条件成立\n\n结尾",
  );
});

test("preserves real code blocks and unclosed streaming fences", () => {
  const source = "```ts\nconst label = '**raw**';\n```\n\n```markdown\n# 尚未完成";
  assert.equal(expandMarkdownDocumentFences(source), source);
});

test("uses the outer fence length so nested code remains intact", () => {
  assert.equal(
    expandMarkdownDocumentFences("````md\n## 文档\n\n```ts\nconst value = 1;\n```\n````"),
    "## 文档\n\n```ts\nconst value = 1;\n```",
  );
});

test("Composer list indentation creates actual nested Markdown and outdent resumes sibling numbering", async () => {
  const { markdownComposerEdit } = await import("../../../apps/desktop/src/features/chat/markdownComposerInput.ts");
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { default: Markdown } = await import("react-markdown");
  const source = "1. parent\n2. child";
  const edit = markdownComposerEdit(source, source.length, source.length, { key: "Tab" });
  assert.ok(edit);
  const nested = source.slice(0, edit.start) + edit.replacement + source.slice(edit.end);
  assert.equal(nested, "1. parent\n    1. child");
  const html = renderToStaticMarkup(createElement(Markdown, { children: nested }));
  assert.match(html, /<li>parent\s*<ol>\s*<li>child<\/li>/);
  const outdent = markdownComposerEdit(nested, nested.length, nested.length, { key: "Tab", shiftKey: true });
  assert.ok(outdent);
  assert.equal(nested.slice(0, outdent.start) + outdent.replacement + nested.slice(outdent.end), source);
  const wide = "100. parent\n101. child";
  const wideEdit = markdownComposerEdit(wide, wide.length, wide.length, {key:"Tab"});
  assert.ok(wideEdit);
  const wideNested = wide.slice(0, wideEdit.start) + wideEdit.replacement + wide.slice(wideEdit.end);
  assert.match(renderToStaticMarkup(createElement(Markdown, { children: wideNested })), /<li>parent\s*<ol>\s*<li>child<\/li>/);
  assert.equal(markdownComposerEdit("\n- later", 0, 0, {key:"Tab"}), null);
  assert.equal(markdownComposerEdit("- text", 3, 3, {key:"Enter",shiftKey:true}), null);
});
