export type MarkdownAst = {
  type: string;
  tagName?: string;
  value?: string;
  properties?: Record<string, unknown>;
  children?: MarkdownAst[];
  position?:
    | {
        start: { offset?: number | undefined };
        end: { offset?: number | undefined };
      }
    | undefined;
  presentation?: {
    language?: string;
    bytes?: number;
    ordinal?: number;
    columns?: number;
  };
};
