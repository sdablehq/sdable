import type { MarkdownScan } from "./markdownBlocks";

export type MarkdownBlockSnapshot = {
  source: string;
  key: string;
  identity: object;
};
export type MarkdownScanSnapshot = {
  text: string;
  blockCount: number;
  rows: readonly MarkdownBlockSnapshot[];
  tail: MarkdownBlockSnapshot | null;
  fallback: boolean;
  reason: string | null;
};

let blockSequence = 0;
function block(
  source: string,
  previous?: MarkdownBlockSnapshot,
): MarkdownBlockSnapshot {
  if (previous && previous.source === source) return previous;

  return {
    source,
    key: previous?.key ?? "block:" + blockSequence++,
    identity: {},
  };
}

export function prepareMarkdownBlocks(
  scan: MarkdownScan,
  previous: MarkdownScanSnapshot | undefined,
  append: boolean,
): Pick<MarkdownScanSnapshot, "rows" | "tail"> {
  if (scan.fallback) return { rows: [], tail: null };
  if (append && previous) {
    let rows = previous.rows;
    if (scan.blocks.length > rows.length) {
      const next: MarkdownBlockSnapshot[] = [];
      for (const row of rows) {
        next.push(row);
      }
      for (let index = rows.length; index < scan.blocks.length; index++) {
        next.push(
          block(
            scan.blocks[index]!,
            index === rows.length ? (previous.tail ?? undefined) : undefined,
          ),
        );
      }
      rows = next;
    }
    const tail = scan.tail
      ? block(
          scan.tail,
          scan.blocks.length === previous.blockCount
            ? (previous.tail ?? undefined)
            : undefined,
        )
      : null;
    return { rows, tail };
  }

  const candidates = new Map<
    string,
    { rows: MarkdownBlockSnapshot[]; next: number }
  >();
  function add(row: MarkdownBlockSnapshot) {
    let bucket = candidates.get(row.source);
    if (!bucket) {
      bucket = { rows: [], next: 0 };
      candidates.set(row.source, bucket);
    }
    bucket.rows.push(row);
  }
  for (const row of previous?.rows ?? []) add(row);
  if (previous?.tail) add(previous.tail);
  function reconcile(source: string): MarkdownBlockSnapshot {
    const bucket = candidates.get(source);
    const candidate = bucket?.rows[bucket.next];
    if (bucket && candidate) {
      bucket.next++;
      return candidate;
    }
    return { source, key: "block:" + blockSequence++, identity: {} };
  }
  const rows: MarkdownBlockSnapshot[] = [];
  for (const source of scan.blocks) rows.push(reconcile(source));
  return { rows, tail: scan.tail ? reconcile(scan.tail) : null };
}
