import type { MarkdownAst } from "./markdownAst";
export function markdownColumnCount(node: MarkdownAst): number {
  return node.presentation?.columns ?? 1;
}
export function markdownOrderedValue(node: MarkdownAst): number | undefined {
  return node.presentation?.ordinal;
}
export function markdownNodeLanguage(node: MarkdownAst | undefined): string {
  return node?.presentation?.language ?? "";
}
export function markdownRetainedBytes(node: MarkdownAst): number {
  return node.presentation?.bytes ?? 0;
}
