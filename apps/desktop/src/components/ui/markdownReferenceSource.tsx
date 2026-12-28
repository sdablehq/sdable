import { createContext, useContext, useMemo, type ReactNode } from "react";
import type { LocalDocumentSource } from "../../lib/localDocument";
import { ChatRenderCache } from "./chatRenderCache";

const MarkdownReferenceSourceContext = createContext<LocalDocumentSource | null>(null);
const SessionImageCache = createContext<ChatRenderCache | null>(null);

export function useSessionImageCache() {
  return useContext(SessionImageCache);
}

export function MarkdownReferenceSourceProvider({ value, children }: { value: LocalDocumentSource | null; children: ReactNode }) {
  const session = value?.kind === "session" ? value.sessionId : null;
  const cache = useMemo(() => session ? new ChatRenderCache(32 * 1024 * 1024, 48) : null, [session]);
  return <MarkdownReferenceSourceContext.Provider value={value}>
    <SessionImageCache.Provider value={cache}>{children}</SessionImageCache.Provider>
  </MarkdownReferenceSourceContext.Provider>;
}

export function useMarkdownReferenceSource(): LocalDocumentSource | null {
  return useContext(MarkdownReferenceSourceContext);
}
