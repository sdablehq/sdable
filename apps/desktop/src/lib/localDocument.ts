import { invoke, isDesktopShellAvailable } from "./desktop";

export type LocalDocumentSource =
  | { kind: "session"; sessionId: string }
  | { kind: "document"; path: string };

export function canOpenLocalDocument(path: string, source: LocalDocumentSource | null): boolean {
  return isDesktopShellAvailable() && (path.startsWith("/") || source !== null);
}

export async function openLocalDocument(
  path: string,
  source: LocalDocumentSource | undefined,
): Promise<void> {
  await invoke("open_local_document", { target: path, source: source ?? null });
}
