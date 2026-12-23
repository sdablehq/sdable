import { createContext } from "react";

// An annotation can only be offered to the active candidate's review.
export type AnnotatedScene = { scene: string; comment: string; id: string };
export const PreviewAnnotation = createContext<{
  draft: AnnotatedScene | null;
  propose: (scene: string, comment: string) => void;
  clear: () => void;
  discuss?: (quote?: string) => void;
} | null>(null);
