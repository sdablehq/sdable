export type TerminalWrite =
  | { readonly kind: "none" }
  | { readonly kind: "append"; readonly text: string }
  | { readonly kind: "reset"; readonly text: string };

export function nextTerminalWrite(written: string, next: string): TerminalWrite {
  if (next === written) return { kind: "none" };
  if (next.startsWith(written)) return { kind: "append", text: next.slice(written.length) };
  return { kind: "reset", text: next };
}
