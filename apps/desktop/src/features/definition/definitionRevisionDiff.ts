import { fromMarkdown } from "mdast-util-from-markdown";

export interface MarkdownBlock {
  type: string;
  source: string;
  startLine: number;
  codeLines: readonly boolean[];
}

export type BlockChange = "same" | "added" | "removed" | "modified";

export interface ComparedBlock {
  change: BlockChange;
  before: MarkdownBlock | null;
  proposed: MarkdownBlock | null;
}

export interface ComparedLine {
  change: BlockChange;
  beforeLine: number | null;
  proposedLine: number | null;
  beforeText: string | null;
  proposedText: string | null;
  beforeRange: readonly [number, number] | null;
  proposedRange: readonly [number, number] | null;
  beforeCode: boolean;
  proposedCode: boolean;
}

export type ComparisonStatus = "same" | "changed" | "added" | "removed";

export interface MarkdownComparison {
  status: ComparisonStatus;
  rows: ComparedBlock[];
  lines: ComparedLine[];
  before: string | undefined;
  proposed: string | undefined;
}

type MarkdownNode = {
  type: string;
  position?: {
    start: { offset?: number | undefined; line?: number | undefined };
    end: { offset?: number | undefined; line?: number | undefined };
  } | undefined;
  children?: readonly MarkdownNode[] | undefined;
};

function normalize(content: string): string {
  return content.replace(/\r\n?/g, "\n");
}

export function markdownBlocks(content: string | undefined, startLine = 1): MarkdownBlock[] {
  if (content === undefined || content.trim() === "") return [];
  const source = normalize(content);
  const tree = fromMarkdown(source) as unknown as MarkdownNode;
  const blocks: MarkdownBlock[] = [];
  const codeLineNumbers = new Set<number>();
  const collectCodeLines = (node: MarkdownNode) => {
    const first = node.position?.start.line;
    const last = node.position?.end.line;
    if (node.type === "code" && first !== undefined && last !== undefined) {
      for (let line = first; line <= last; line += 1) codeLineNumbers.add(line + startLine - 1);
    }
    for (const child of node.children ?? []) collectCodeLines(child);
  };
  collectCodeLines(tree);
  const collect = (node: MarkdownNode) => {
    const start = node.position?.start.offset;
    const end = node.position?.end.offset;
    if (start === undefined || end === undefined) return;
    const raw = source.slice(start, end);
    const block = raw.trim();
    const line = (node.position?.start.line ?? source.slice(0, start).split("\n").length) + startLine - 1
      + (raw.length - raw.trimStart().length ? raw.slice(0, raw.length - raw.trimStart().length).split("\n").length - 1 : 0);
    if (block) blocks.push({
      type: node.type,
      source: block,
      startLine: line,
      codeLines: block.split("\n").map((_, index) => codeLineNumbers.has(line + index)),
    });
  };
  for (const node of tree.children ?? []) {
    if (node.type === "list") for (const item of node.children ?? []) collect(item);
    else collect(node);
  }
  return blocks;
}

function identity(block: MarkdownBlock): string {
  return `${block.type}\u0000${block.source}`;
}

function same(before: MarkdownBlock, proposed: MarkdownBlock): ComparedBlock {
  return { change: "same", before, proposed };
}

function difference(left: readonly MarkdownBlock[], right: readonly MarkdownBlock[]): ComparedBlock[] {
  const rows: ComparedBlock[] = [];
  for (let index = 0; index < Math.max(left.length, right.length); index += 1) {
    const before = left[index] ?? null;
    const proposed = right[index] ?? null;
    rows.push({
      change: before && proposed ? "modified" : before ? "removed" : "added",
      before,
      proposed,
    });
  }
  return rows;
}

function alignBlocks(before: readonly MarkdownBlock[], proposed: readonly MarkdownBlock[]): ComparedBlock[] {
  let prefix = 0;
  while (prefix < before.length && prefix < proposed.length && identity(before[prefix]!) === identity(proposed[prefix]!)) prefix += 1;
  let suffix = 0;
  while (suffix < before.length - prefix && suffix < proposed.length - prefix
    && identity(before[before.length - suffix - 1]!) === identity(proposed[proposed.length - suffix - 1]!)) suffix += 1;

  const left = before.slice(prefix, before.length - suffix);
  const right = proposed.slice(prefix, proposed.length - suffix);
  const rows: ComparedBlock[] = [];
  for (let index = 0; index < prefix; index += 1) rows.push(same(before[index]!, proposed[index]!));

  if (left.length === 0) rows.push(...difference([], right));
  else if (right.length === 0) rows.push(...difference(left, []));
  else {
    const matches: Uint32Array[] = Array.from({ length: left.length + 1 }, () => new Uint32Array(right.length + 1));
    for (let i = left.length - 1; i >= 0; i -= 1) {
      const row = matches[i]!;
      const next = matches[i + 1]!;
      for (let j = right.length - 1; j >= 0; j -= 1) {
        row[j] = identity(left[i]!) === identity(right[j]!) ? next[j + 1]! + 1 : Math.max(next[j]!, row[j + 1]!);
      }
    }
    let i = 0;
    let j = 0;
    let removed: MarkdownBlock[] = [];
    let added: MarkdownBlock[] = [];
    const flush = () => {
      if (removed.length === 0 && added.length === 0) return;
      rows.push(...difference(removed, added));
      removed = [];
      added = [];
    };
    while (i < left.length || j < right.length) {
      if (i < left.length && j < right.length && identity(left[i]!) === identity(right[j]!)) {
        flush();
        rows.push(same(left[i]!, right[j]!));
        i += 1;
        j += 1;
      } else if (j >= right.length || (i < left.length && matches[i + 1]![j]! >= matches[i]![j + 1]!)) {
        removed.push(left[i]!);
        i += 1;
      } else {
        added.push(right[j]!);
        j += 1;
      }
    }
    flush();
  }

  for (let index = 0; index < suffix; index += 1) {
    rows.push(same(before[before.length - suffix + index]!, proposed[proposed.length - suffix + index]!));
  }
  return rows;
}

function codePointStep(text: string, index: number): number {
  const code = text.charCodeAt(index);
  return code >= 0xD800 && code <= 0xDBFF && text.charCodeAt(index + 1) >= 0xDC00 && text.charCodeAt(index + 1) <= 0xDFFF ? 2 : 1;
}

function previousCodePointStart(text: string, index: number, minimum: number): number {
  if (index <= minimum) return index;
  const low = text.charCodeAt(index - 1);
  if (low >= 0xDC00 && low <= 0xDFFF && index - 2 >= minimum) {
    const high = text.charCodeAt(index - 2);
    if (high >= 0xD800 && high <= 0xDBFF) return index - 2;
  }
  return index - 1;
}

export function changedRange(before: string, proposed: string): { before: readonly [number, number] | null; proposed: readonly [number, number] | null } {
  let prefix = 0;
  while (prefix < before.length && prefix < proposed.length) {
    const step = codePointStep(before, prefix);
    if (prefix + step > proposed.length) break;
    const beforePoint = before.slice(prefix, prefix + step);
    const proposedPoint = proposed.slice(prefix, prefix + codePointStep(proposed, prefix));
    if (beforePoint !== proposedPoint) break;
    prefix += step;
  }
  let beforeEnd = before.length;
  let proposedEnd = proposed.length;
  while (beforeEnd > prefix && proposedEnd > prefix) {
    const beforeStart = previousCodePointStart(before, beforeEnd, prefix);
    const proposedStart = previousCodePointStart(proposed, proposedEnd, prefix);
    if (before.slice(beforeStart, beforeEnd) !== proposed.slice(proposedStart, proposedEnd)) break;
    beforeEnd = beforeStart;
    proposedEnd = proposedStart;
  }
  return {
    before: prefix < beforeEnd ? [prefix, beforeEnd] : null,
    proposed: prefix < proposedEnd ? [prefix, proposedEnd] : null,
  };
}

function sameLines(before: MarkdownBlock, proposed: MarkdownBlock): ComparedLine[] {
  const beforeLines = before.source.split("\n");
  const proposedLines = proposed.source.split("\n");
  return beforeLines.map((text, index) => ({
    change: "same",
    beforeLine: before.startLine + index,
    proposedLine: proposed.startLine + index,
    beforeText: text,
    proposedText: proposedLines[index] ?? text,
    beforeRange: null,
    proposedRange: null,
    beforeCode: before.codeLines[index] ?? false,
    proposedCode: proposed.codeLines[index] ?? false,
  }));
}

function oneSidedLine(text: string, lineNumber: number | null, change: "added" | "removed", code: boolean): ComparedLine {
  return {
    change,
    beforeLine: change === "removed" ? lineNumber : null,
    proposedLine: change === "added" ? lineNumber : null,
    beforeText: change === "removed" ? text : null,
    proposedText: change === "added" ? text : null,
    beforeRange: null,
    proposedRange: null,
    beforeCode: change === "removed" && code,
    proposedCode: change === "added" && code,
  };
}

function oneSidedLines(block: MarkdownBlock, change: "added" | "removed"): ComparedLine[] {
  return block.source.split("\n").map((text, index) =>
    oneSidedLine(text, block.startLine + index, change, block.codeLines[index] ?? false));
}

function matchedLine(before: string, beforeLine: number, proposed: string, proposedLine: number, change: "same" | "modified", beforeCode = false, proposedCode = false): ComparedLine {
  if (change === "same") {
    return { change, beforeLine, proposedLine, beforeText: before, proposedText: proposed, beforeRange: null, proposedRange: null, beforeCode, proposedCode };
  }
  const range = changedRange(before, proposed);
  return { change, beforeLine, proposedLine, beforeText: before, proposedText: proposed, beforeRange: range.before, proposedRange: range.proposed, beforeCode, proposedCode };
}

function pairedLines(before: string[], beforeStart: number, proposed: string[], proposedStart: number, beforeCode: readonly boolean[] = [], proposedCode: readonly boolean[] = []): ComparedLine[] {
  if (before.length * proposed.length > 4_000_000) {
    const lines: ComparedLine[] = [];
    for (let index = 0; index < Math.max(before.length, proposed.length); index += 1) {
      const left = before[index];
      const right = proposed[index];
      if (left !== undefined && right !== undefined) lines.push(matchedLine(left, beforeStart + index, right, proposedStart + index, left === right ? "same" : "modified", beforeCode[index] ?? false, proposedCode[index] ?? false));
      else if (left !== undefined) lines.push(oneSidedLine(left, beforeStart + index, "removed", beforeCode[index] ?? false));
      else if (right !== undefined) lines.push(oneSidedLine(right, proposedStart + index, "added", proposedCode[index] ?? false));
    }
    return lines;
  }
  const matches: Uint32Array[] = Array.from({ length: before.length + 1 }, () => new Uint32Array(proposed.length + 1));
  for (let i = before.length - 1; i >= 0; i -= 1) {
    const row = matches[i]!;
    const next = matches[i + 1]!;
    for (let j = proposed.length - 1; j >= 0; j -= 1) {
      row[j] = before[i] === proposed[j] ? next[j + 1]! + 1 : Math.max(next[j]!, row[j + 1]!);
    }
  }
  const result: ComparedLine[] = [];
  const removed: { text: string; line: number; index: number }[] = [];
  const added: { text: string; line: number; index: number }[] = [];
  const flush = () => {
    const count = Math.min(removed.length, added.length);
    for (let index = 0; index < count; index += 1) {
      result.push(matchedLine(removed[index]!.text, removed[index]!.line, added[index]!.text, added[index]!.line, "modified", beforeCode[removed[index]!.index] ?? false, proposedCode[added[index]!.index] ?? false));
    }
    for (let index = count; index < removed.length; index += 1) {
      result.push(oneSidedLine(removed[index]!.text, removed[index]!.line, "removed", beforeCode[removed[index]!.index] ?? false));
    }
    for (let index = count; index < added.length; index += 1) {
      result.push(oneSidedLine(added[index]!.text, added[index]!.line, "added", proposedCode[added[index]!.index] ?? false));
    }
    removed.length = 0;
    added.length = 0;
  };
  let i = 0;
  let j = 0;
  while (i < before.length || j < proposed.length) {
    if (i < before.length && j < proposed.length && before[i] === proposed[j]) {
      flush();
      result.push(matchedLine(before[i]!, beforeStart + i, proposed[j]!, proposedStart + j, "same", beforeCode[i] ?? false, proposedCode[j] ?? false));
      i += 1;
      j += 1;
    } else if (j >= proposed.length || (i < before.length && matches[i + 1]![j]! >= matches[i]![j + 1]!)) {
      removed.push({ text: before[i]!, line: beforeStart + i, index: i });
      i += 1;
    } else {
      added.push({ text: proposed[j]!, line: proposedStart + j, index: j });
      j += 1;
    }
  }
  flush();
  return result;
}

function blockLines(before: MarkdownBlock | null, proposed: MarkdownBlock | null): ComparedLine[] {
  if (before && proposed) {
    if (before.source === proposed.source) return sameLines(before, proposed);
    return pairedLines(before.source.split("\n"), before.startLine, proposed.source.split("\n"), proposed.startLine, before.codeLines, proposed.codeLines);
  }
  if (before) return oneSidedLines(before, "removed");
  if (proposed) return oneSidedLines(proposed, "added");
  return [];
}

export function compareMarkdown(before: string | undefined, proposed: string | undefined, beforeStartLine = 1, proposedStartLine = 1): MarkdownComparison {
  const hasBefore = before !== undefined && before.trim() !== "";
  const hasProposed = proposed !== undefined && proposed.trim() !== "";
  const rows = alignBlocks(hasBefore ? markdownBlocks(before, beforeStartLine) : [], hasProposed ? markdownBlocks(proposed, proposedStartLine) : []);
  const lines = rows.flatMap(row => blockLines(row.before, row.proposed));
  const status: ComparisonStatus = !hasBefore && !hasProposed ? "same"
    : !hasBefore ? "added"
      : !hasProposed ? "removed"
        : rows.some(row => row.change !== "same") ? "changed" : "same";
  return {
    status,
    rows,
    lines,
    before: hasBefore ? before : undefined,
    proposed: hasProposed ? proposed : undefined,
  };
}
