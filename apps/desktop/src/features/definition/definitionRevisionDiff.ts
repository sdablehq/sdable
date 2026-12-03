import { fromMarkdown } from "mdast-util-from-markdown";

export interface MarkdownBlock {
  type: string;
  source: string;
}

export type BlockChange = "same" | "added" | "removed" | "modified";

export interface ComparedBlock {
  change: BlockChange;
  before: MarkdownBlock | null;
  proposed: MarkdownBlock | null;
}

export type ComparisonStatus = "same" | "changed" | "added" | "removed";

export interface MarkdownComparison {
  status: ComparisonStatus;
  rows: ComparedBlock[];
  before: string | undefined;
  proposed: string | undefined;
}

type MarkdownNode = {
  type: string;
  position?: {
    start: { offset?: number | undefined };
    end: { offset?: number | undefined };
  } | undefined;
  children?: readonly MarkdownNode[] | undefined;
};

function normalize(content: string): string {
  return content.replace(/\r\n?/g, "\n");
}

export function markdownBlocks(content: string | undefined): MarkdownBlock[] {
  if (content === undefined || content.trim() === "") return [];
  const source = normalize(content);
  const tree = fromMarkdown(source) as unknown as MarkdownNode;
  const blocks: MarkdownBlock[] = [];
  const collect = (node: MarkdownNode) => {
    const start = node.position?.start.offset;
    const end = node.position?.end.offset;
    if (start === undefined || end === undefined) return;
    const block = source.slice(start, end).trim();
    if (block) blocks.push({ type: node.type, source: block });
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

export function compareMarkdown(before: string | undefined, proposed: string | undefined): MarkdownComparison {
  const hasBefore = before !== undefined && before.trim() !== "";
  const hasProposed = proposed !== undefined && proposed.trim() !== "";
  const rows = alignBlocks(hasBefore ? markdownBlocks(before) : [], hasProposed ? markdownBlocks(proposed) : []);
  const status: ComparisonStatus = !hasBefore && !hasProposed ? "same"
    : !hasBefore ? "added"
      : !hasProposed ? "removed"
        : rows.some(row => row.change !== "same") ? "changed" : "same";
  return {
    status,
    rows,
    before: hasBefore ? before : undefined,
    proposed: hasProposed ? proposed : undefined,
  };
}
