export const IMAGE_MARKER = "￼";

export function composerImageOffsets(draft: string): number[] {
  const offsets: number[] = [];
  let textOffset = 0;
  for (const character of draft) {
    if (character === IMAGE_MARKER) offsets.push(textOffset);
    else textOffset += character.length;
  }
  return offsets;
}

export function composerMarkers(draft: string): number {
  let count = 0;
  for (const character of draft) if (character === IMAGE_MARKER) count += 1;
  return count;
}

export function parseComposerDraft(draft: string) {
  return {
    content: draft.split(IMAGE_MARKER).join(""),
    imageOffsets: composerImageOffsets(draft),
  };
}

export function draftWithImageOffsets(
  content: string,
  offsets: readonly number[],
): string {
  const ordered = [...offsets].sort((a, b) => a - b);
  let draft = "";
  let cursor = 0;
  for (const offset of ordered) {
    const bounded = Math.max(cursor, Math.min(offset, content.length));
    draft += content.slice(cursor, bounded) + IMAGE_MARKER;
    cursor = bounded;
  }
  return draft + content.slice(cursor);
}

export function insertImageMarkers(
  draft: string,
  contentOffset: number,
  count: number,
): string {
  if (count <= 0) return draft;
  let before = "";
  let after = "";
  let consumed = 0;
  let inserted = false;
  for (const character of draft) {
    if (!inserted && consumed >= contentOffset) {
      before += IMAGE_MARKER.repeat(count);
      inserted = true;
    }
    if (inserted || character === IMAGE_MARKER) {
      after += character;
    } else {
      before += character;
      consumed += character.length;
    }
  }
  if (!inserted) before += IMAGE_MARKER.repeat(count);
  return before + after;
}

export function removeImageMarker(draft: string, index: number): string {
  if (index < 0) return draft;
  let seen = 0;
  let result = "";
  for (const character of draft) {
    if (character === IMAGE_MARKER && seen++ === index) continue;
    result += character;
  }
  return result;
}

export function normalizeImageMarkers(
  draft: string,
  imageCount: number,
): string {
  let next = draft;
  let count = composerMarkers(next);
  if (count < imageCount) next += IMAGE_MARKER.repeat(imageCount - count);
  while (count > imageCount) {
    next = removeImageMarker(next, count - 1);
    count -= 1;
  }
  return next;
}

export function blocksBeforeOffset(
  blocks: readonly string[],
  blockIndex: number,
): number {
  return blocks
    .slice(0, blockIndex)
    .reduce((total, block) => total + block.length, 0);
}

export type OrderedInputBlock =
  { kind: "text"; text: string } | { kind: "image"; index: number };

export function orderedInputBlocks(
  content: string,
  offsets: readonly number[],
): OrderedInputBlock[] | null {
  let previous = 0;
  const blocks: OrderedInputBlock[] = [];
  for (const [index, offset] of offsets.entries()) {
    if (offset < previous || offset > content.length) return null;
    blocks.push({ kind: "text", text: content.slice(previous, offset) });
    blocks.push({ kind: "image", index });
    previous = offset;
  }
  blocks.push({ kind: "text", text: content.slice(previous) });
  return blocks;
}

export function markerContentOffsets(draft: string): number[] {
  return composerImageOffsets(draft);
}

export function markerInsertionOrdinal(draft: string, contentOffset: number): number {
  return composerImageOffsets(draft).filter(offset => offset < contentOffset).length;
}
