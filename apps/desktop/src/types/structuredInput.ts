import type { AnnotationCapture } from "../lib/annotations/capture.ts";

export type AnnotationBlock = {
  type: "annotation";
  mode: "edit" | "quote";
  target: {
    space?: string;
    experiment: string;
    revision: number;
    workspaceRevision: number;
    title: string;
    entry: string;
    format: string;
  };
  notes: {
    id: string;
    text: string;
    scene: string;
    locator: string;
    screen: { width: number; height: number };
    capture?: AnnotationCapture | undefined;
  }[];
};

export type InputBlock = AnnotationBlock;
export type StructuredInput = { text: string; blocks: InputBlock[] };

export function inputFields(text: string, blocks?: InputBlock[]) {
  if (!blocks?.length) return { content: text };
  return {
    content: text || blocks.flatMap((block) => block.notes.map((note) => note.text)).join("\n"),
    structured: { text, blocks },
  };
}
