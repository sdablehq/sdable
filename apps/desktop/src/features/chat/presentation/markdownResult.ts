import { parseMarkdown } from "./markdownParser";
import { localImageDestination } from "../../../lib/markdownImagePath";
import type { MarkdownAst } from "./markdownAst";
import { markdownColumnCount } from "./markdownMetadata";
function safeUrl(value: string): string {
  let prefix = "";
  for (let index = 0; index < value.length; index++) {
    const char = value.charAt(index);

    if (char === "/" || char === "?" || char === "#") return value;
    if (char === ":")
      return ["http", "https", "irc", "ircs", "mailto", "xmpp"].includes(prefix)
        ? value
        : "";
    if (prefix.length < 7) {
      prefix += char.toLowerCase();
    }
  }
  return value;
}
function prepare(node: MarkdownAst): number {
  let size =
    384 + (node.value?.length ?? 0) * 2 + (node.children?.length ?? 0) * 8;

  if (node.type === "raw") {
    node.type = "text";
  }
  node.presentation ??= {};
  const props = node.properties;
  if (props) {
    for (const value of Object.values(props)) {
      if (typeof value === "string") size += value.length * 2;
      else if (Array.isArray(value)) {
        for (const item of value) {
          if (typeof item === "string") size += item.length * 2;
        }
      }
    }
    if (node.tagName === "code" && Array.isArray(props.className)) {
      let language = "";
      for (const value of props.className) {
        if (typeof value !== "string" || !value.startsWith("language-"))
          continue;
        for (let index = 9; index < value.length; index++) {
          const char = value.charAt(index);

          if (!/[A-Za-z0-9_]/.test(char)) break;

          language += char;
        }
        break;
      }
      node.presentation.language = language;
      size += language.length * 2;
    }
    for (const key of ["href", "src"]) {
      const value = props[key];
      if (typeof value === "string") {
        props[key] = safeUrl(node.tagName === "img" && key === "src" ? localImageDestination(value) : value);
      }
    }
  }
  if (node.children) {
    let ordinal = typeof props?.start === "number" ? props.start : 1;
    let count = 0;
    for (const child of node.children) {
      if (node.tagName === "ol" && child.tagName === "li") {
        child.presentation ??= {};
        child.presentation.ordinal = ordinal++;
      }
      size += prepare(child);
      if (
        node.tagName === "tr" &&
        (child.tagName === "td" || child.tagName === "th")
      )
        count++;
      if (child.tagName === "tr")
        count = Math.max(count, markdownColumnCount(child));
    }
    if (count) {
      node.presentation.columns = count;
    }
  }
  return size;
}
export function renderMarkdown(source: string): MarkdownAst {
  const tree: MarkdownAst = parseMarkdown(source);
  const size = prepare(tree);
  tree.presentation ??= {};
  tree.presentation.bytes = size;
  return tree;
}
