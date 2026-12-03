export const MARKDOWN_LIST_INDENT = "    ";

type MarkdownListKind = "unordered" | "ordered";

export interface MarkdownListItem {
  indent: string;
  marker: string;
  spacing: string;
  content: string;
  kind: MarkdownListKind;
}

export type MarkdownComposerEdit = {
      kind: "replace";
      start: number;
      end: number;
      replacement: string;
      selectionStart: number;
      selectionEnd: number;
};

export interface MarkdownComposerEditIntent {
  key: string;
  shiftKey?: boolean;
  ctrlKey?: boolean;
  metaKey?: boolean;
  altKey?: boolean;
  isComposing?: boolean;
}

const LIST_ITEM_PATTERN = /^([ \t]*)([-+*]|\d{1,9}[.)])([ \t]+)(.*)$/;

export function parseMarkdownListItem(line: string): MarkdownListItem | null {
  const match = LIST_ITEM_PATTERN.exec(line);
  if (!match) return null;
  const [, indent, marker, spacing, content] = match;
  if (indent === undefined || !marker || spacing === undefined || content === undefined) {
    return null;
  }
  return {
    indent,
    marker,
    spacing,
    content,
    kind: /^\d/.test(marker) ? "ordered" : "unordered",
  };
}

function currentLine(value: string, selectionStart: number): { start: number; end: number; text: string } {
  const previousNewline = selectionStart === 0 ? -1 : value.lastIndexOf("\n", selectionStart - 1);
  const start = previousNewline + 1;
  const newline = value.indexOf("\n", selectionStart);
  const end = newline === -1 ? value.length : newline;
  return { start, end, text: value.slice(start, end) };
}

function orderedMarkerAfter(marker: string): string {
  const match = /^(\d+)([.)])$/.exec(marker);
  if (!match) return marker;
  return `${Number.parseInt(match[1]!, 10) + 1}${match[2]}`;
}

function replace(
  start: number,
  end: number,
  replacement: string,
  selectionStart: number,
  selectionEnd = selectionStart,
): MarkdownComposerEdit {
  return { kind: "replace", start, end, replacement, selectionStart, selectionEnd };
}

function lineForIndentEdit(
  value: string,
  selectionStart: number,
  selectionEnd: number,
  shiftKey: boolean,
): MarkdownComposerEdit | null {
  const line = currentLine(value, selectionStart);
  const item = parseMarkdownListItem(line.text);
  if (!item) return null;
  const removed = item.indent.startsWith(MARKDOWN_LIST_INDENT) ? MARKDOWN_LIST_INDENT.length
    : item.indent.startsWith("\t") ? 1 : item.indent.length;
  if (shiftKey && !removed) return null;
  const previousItems = value.slice(0, line.start).trimEnd().split("\n").reverse()
    .map(parseMarkdownListItem).filter((previous): previous is MarkdownListItem => previous !== null);
  let indent = shiftKey ? item.indent.slice(removed) : `${MARKDOWN_LIST_INDENT}${item.indent}`;
  const parent = previousItems.find(previous => shiftKey
    ? previous.indent.length < item.indent.length
    : previous.indent.length <= item.indent.length);
  if (parent && shiftKey) indent = parent.indent;
  else if (parent?.indent === item.indent) {
    indent = item.indent + " ".repeat(Math.max(MARKDOWN_LIST_INDENT.length, parent.marker.length + parent.spacing.length));
  }
  let marker = item.marker;
  if (item.kind === "ordered") {
    marker = `1${item.marker.at(-1)}`;
    for (const previous of previousItems) {
      if (previous.indent.length < indent.length) break;
      if (previous.indent.length === indent.length) {
        if (previous.kind === "ordered") marker = orderedMarkerAfter(previous.marker);
        break;
      }
    }
  }
  const prefix = `${indent}${marker}${item.spacing}`;
  const previousLength = item.indent.length + item.marker.length + item.spacing.length;
  const delta = prefix.length - previousLength;
  return replace(line.start, line.start + previousLength, prefix,
    Math.max(line.start, selectionStart + delta), Math.max(line.start, selectionEnd + delta));
}

function lineForListContinuation(value: string, selectionStart: number, selectionEnd: number): MarkdownComposerEdit | null {
  if (selectionStart !== selectionEnd) return null;
  const line = currentLine(value, selectionStart);
  const item = parseMarkdownListItem(line.text);
  if (!item) return null;
  if (selectionStart < line.end) return null;

  if (!item.content.trim()) {
    return replace(line.start, line.end, "\n", line.start + 1);
  }

  const marker = item.kind === "ordered" ? orderedMarkerAfter(item.marker) : item.marker;
  const prefix = `\n${item.indent}${marker}${item.spacing}`;
  return replace(selectionStart, selectionEnd, prefix, selectionStart + prefix.length);
}

export function markdownComposerEdit(
  value: string,
  selectionStart: number,
  selectionEnd: number,
  intent: MarkdownComposerEditIntent,
): MarkdownComposerEdit | null {
  if (intent.isComposing || intent.ctrlKey || intent.metaKey || intent.altKey) return null;
  if (intent.key === "Tab") return lineForIndentEdit(value, selectionStart, selectionEnd, Boolean(intent.shiftKey));
  if (intent.key === "Enter" && intent.shiftKey) return lineForListContinuation(value, selectionStart, selectionEnd);
  return null;
}

export function applyMarkdownComposerEdit(target: HTMLTextAreaElement, edit: MarkdownComposerEdit): boolean {
  const before = target.value;
  const selectionStart = target.selectionStart;
  const selectionEnd = target.selectionEnd;
  const expected = `${before.slice(0, edit.start)}${edit.replacement}${before.slice(edit.end)}`;
  target.setSelectionRange(edit.start, edit.end);
  try {
    target.ownerDocument.execCommand("insertText", false, edit.replacement);
    if (target.value === expected) {
      target.setSelectionRange(edit.selectionStart, edit.selectionEnd);
      return true;
    }
  } catch {
  }
  target.setSelectionRange(selectionStart, selectionEnd);
  return false;
}
