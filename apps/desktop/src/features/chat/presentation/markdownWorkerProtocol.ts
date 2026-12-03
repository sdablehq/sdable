import type { MarkdownAst } from "./markdownAst";
import type { AppResponse } from "../../../types/errors";
export type MarkdownRequest = { id: number; source: string };
export type MarkdownReply =
  { id: number; tree: MarkdownAst } | { id: number; error: AppResponse };
