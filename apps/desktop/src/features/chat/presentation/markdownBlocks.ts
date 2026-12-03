
export const markdownWorkMetrics = {
  scanCalls: 0,
  appendedCharacters: 0,
  resumedCharacters: 0,
  committedBlocks: 0,
  blocks: 0,
  fallback: 0,
  resets: 0,
};

export function resetMarkdownWorkMetrics(): void {
  markdownWorkMetrics.scanCalls = 0;
  markdownWorkMetrics.appendedCharacters = 0;
  markdownWorkMetrics.resumedCharacters = 0;
  markdownWorkMetrics.committedBlocks = 0;
  markdownWorkMetrics.blocks = 0;
  markdownWorkMetrics.fallback = 0;
  markdownWorkMetrics.resets = 0;
}

type Container =
  | { readonly kind: "list"; readonly indent: number; blank: boolean }
  | { readonly kind: "quote"; readonly indent: number; blank: boolean }
  | { readonly kind: "indented"; blank: boolean };

export type MarkdownScan = {
  readonly text: string;
  readonly blocks: readonly string[];
  readonly tail: string;
  readonly fallback: boolean;
  readonly reason: string | null;
  readonly state: ScanState;
};

type ScanState = {
  text: string;
  lines: string[];
  next: number;
  blockStart: number;
  blocks: string[];
  container: Container | null;
  fence: { marker: "`" | "~"; length: number } | null;
  fallback: boolean;
  reason: string | null;
};

const FENCE_OPEN = /^ {0,3}(`{3,}|~{3,})([^\r\n]*)$/;
const FENCE_CLOSE = /^ {0,3}(`{3,}|~{3,})[ \t]*$/;
const LIST_ITEM = /^( {0,3})([-+*]|\d{1,9}[.)])([ \t]|$)/;
const QUOTE = /^ {0,3}>/;
const INDENTED = /^(?: {4}|\t)/;
const ATX_OR_BREAK = /^ {0,3}(?:#{1,6}(?:[ \t]|$)|`{3,}|~{3,}|(?:[-*_])(?:[ \t]*[-*_]){2,}[ \t]*$)/;
const DEFINITION = /^ {0,3}\[(?!\^)[^\]]+\]:[ \t]?/;
const FOOTNOTE = /^ {0,3}\[\^[^\]]+\]:/;
const HTML_BLOCK = /^ {0,3}<(?:[A-Za-z][A-Za-z0-9-]*(?:[\s/>]|$)|\/[A-Za-z]|!|\?)/;

function blank(line: string): boolean {
  return /^[ \t]*$/.test(line);
}

function leading(line: string): number {
  const match = /^ */.exec(line);
  return match ? match[0].length : 0;
}

function fenceStart(line: string): { marker: "`" | "~"; length: number } | null {
  const match = FENCE_OPEN.exec(line);
  if (!match?.[1]) return null;
  const info = match[2]?.trim() ?? "";
  if (match[1][0] === "`" && info.includes("`")) return null;
  return { marker: match[1][0] as "`" | "~", length: match[1].length };
}

function closesFence(line: string, fence: { marker: "`" | "~"; length: number }): boolean {
  const match = FENCE_CLOSE.exec(line);
  return Boolean(match?.[1]?.startsWith(fence.marker) && match[1].length >= fence.length);
}

function emptyState(): ScanState {
  return {
    text: "", lines: [""], next: 0, blockStart: 0, blocks: [],
    container: null, fence: null, fallback: false, reason: null,
  };
}

function reset(state: ScanState, text: string, reason: string): MarkdownScan {
  markdownWorkMetrics.resets += 1;
  markdownWorkMetrics.resumedCharacters += text.length;
  Object.assign(state, emptyState());
  state.text = text;
  state.lines = text.split("\n");
  state.reason = reason;
  return finish(state);
}

function sourceOf(state: ScanState, start: number, end: number): string {
  let first = start;
  let last = end;
  while (first < last && blank(state.lines[first]!)) first += 1;
  while (last > first && blank(state.lines[last - 1]!)) last -= 1;
  return last > first ? state.lines.slice(first, last).join("\n") : "";
}

function commit(state: ScanState, end: number, start = state.blockStart): boolean {
  const source = sourceOf(state, start, end);
  state.blockStart = end;
  if (!source) return false;
  state.blocks.push(source);
  markdownWorkMetrics.committedBlocks += 1;
  return true;
}

function fallback(state: ScanState, reason: string): void {
  if (state.fallback) return;
  state.fallback = true;
  state.reason = reason;
  markdownWorkMetrics.fallback += 1;
}

function containerContent(line: string): string {
  let value = line;
  while (true) {
    const before = value;
    value = value.replace(/^ {0,3}>[ \t]?/, "");
    const item = /^ {0,3}(?:[-+*]|\d{1,9}[.)])[ \t]+/.exec(value);
    if (item) value = value.slice(item[0].length);
    value = value.replace(/^[ \t]{0,4}/, "");
    if (value === before) break;
  }
  return value;
}

function unsafeStart(line: string): string | null {
  const content = containerContent(line);
  if (/^ {0,3}\[/.test(line)) return "reference-definition";
  if (DEFINITION.test(content) || DEFINITION.test(line)) return "reference-definition";
  if (FOOTNOTE.test(content) || FOOTNOTE.test(line)) return "footnote-definition";
  if ((HTML_BLOCK.test(content) || HTML_BLOCK.test(line)) && !/^ {0,3}<(?:https?|mailto):/i.test(content)) return "html-block";
  return null;
}

function consume(state: ScanState, line: string): void {
  if (state.fence) {
    if (closesFence(line, state.fence)) {
      state.fence = null;
      if (!state.container) commit(state, state.next + 1);
    }
    return;
  }
  const unsafe = unsafeStart(line);
  if (unsafe) { fallback(state, unsafe); return; }
  if (blank(line)) {
    if (!state.container) {
      commit(state, state.next);
      state.blockStart = state.next + 1;
    } else {
      state.container.blank = true;
    }
    return;
  }
  const indent = leading(line);
  if (state.container) {
    const container = state.container;
    let closed = false;
    if (container.kind === "indented") {
      closed = indent < 4;
    } else if (container.kind === "quote") {
      closed = container.blank && !QUOTE.test(line) && indent < 2;
    } else {
      const marker = LIST_ITEM.test(line);
      closed = container.blank && indent === 0 && !marker && !QUOTE.test(line);
      if (!closed && !container.blank && indent === 0 && ATX_OR_BREAK.test(line)) closed = true;
    }
    if (!closed) {
      container.blank = false;
      return;
    }
    commit(state, state.next);
    state.container = null;
    state.blockStart = state.next;
  }
  const start = fenceStart(line);
  if (start) {
    state.fence = start;
    return;
  }
  const item = LIST_ITEM.exec(line);
  if (item) {
    state.container = { kind: "list", indent: indent + item[2]!.length + 1, blank: false };
    return;
  }
  if (QUOTE.test(line)) {
    state.container = { kind: "quote", indent, blank: false };
    return;
  }
  if (INDENTED.test(line)) {
    state.container = { kind: "indented", blank: false };
  }
}

function finish(state: ScanState, completed?: readonly string[]): MarkdownScan {
  const lines = state.lines;
  const complete = lines.length - 1;
  for (; state.next < complete;) {
    const index = state.next;
    consume(state, lines[index]!);
    state.next = index + 1;
    if (state.fallback) break;
  }
  if (!state.fallback && state.next === lines.length - 1) {
    const pending = lines[lines.length - 1]!;
    if (pending.length > 0) {
      const unsafe = unsafeStart(pending);
      if (unsafe) fallback(state, unsafe);
    }
  }
  const tail = state.fallback ? "" : sourceOf(state, state.blockStart, lines.length);
  markdownWorkMetrics.blocks = state.blocks.length;
  return Object.freeze({
    text: state.text,
    blocks: completed?.length === state.blocks.length ? completed : [...state.blocks],
    tail,
    fallback: state.fallback,
    reason: state.reason,
    state,
  });
}

export function scanMarkdownBlocks(previous: MarkdownScan | undefined, text: string): MarkdownScan {
  markdownWorkMetrics.scanCalls += 1;
  if (!previous) {
    const state = emptyState();
    state.text = text;
    state.lines = text.split("\n");
    return finish(state);
  }
  if (previous.text === text) return previous;
  const state = previous.state;
  if (previous.fallback) {
    if (text.startsWith(previous.text)) {
      state.text = text;
      const parts = text.slice(previous.text.length).split("\n");
      state.lines[state.lines.length - 1] += parts[0]!;
      for (let index = 1; index < parts.length; index += 1) state.lines.push(parts[index]!);
      markdownWorkMetrics.appendedCharacters += text.length - previous.text.length;
      return Object.freeze({ ...previous, text, state });
    }
    return reset(state, text, "replaced");
  }
  if (text.startsWith(previous.text)) {
    markdownWorkMetrics.appendedCharacters += text.length - previous.text.length;
  } else {
    return reset(state, text, "replaced");
  }
  state.text = text;
  const parts = text.slice(previous.text.length).split("\n");
  state.lines[state.lines.length - 1] += parts[0]!;
  for (let index = 1; index < parts.length; index += 1) state.lines.push(parts[index]!);
  return finish(state, previous.blocks);
}
