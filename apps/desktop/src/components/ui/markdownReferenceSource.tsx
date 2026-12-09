import { createContext, useContext, type ReactNode } from "react";
import type { LocalDocumentSource } from "../../lib/localDocument";

const MarkdownReferenceSourceContext = createContext<LocalDocumentSource | null>(null);

export function MarkdownReferenceSourceProvider({ value, children }: { value: LocalDocumentSource | null; children: ReactNode }) {
  return <MarkdownReferenceSourceContext.Provider value={value}>{children}</MarkdownReferenceSourceContext.Provider>;
}

export function useMarkdownReferenceSource(): LocalDocumentSource | null {
  return useContext(MarkdownReferenceSourceContext);
}
