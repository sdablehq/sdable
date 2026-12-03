import { CallToolResultSchema, type CallToolResult } from "@modelcontextprotocol/sdk/types.js";

type ToolOutcome = {
  isError: boolean;
  message: string;
  data?: unknown;
  content?: CallToolResult["content"];
  _meta?: CallToolResult["_meta"];
};

export function mcpToolResult(result: unknown): CallToolResult {
  if (result === null || typeof result !== "object"
    || !("isError" in result) || typeof result.isError !== "boolean"
    || !("message" in result) || typeof result.message !== "string" || !result.message.trim()) {
    throw new Error("Invalid Sdable tool outcome");
  }
  const outcome = result as ToolOutcome;
  const structuredContent = {
    message: outcome.message,
    ...("data" in outcome ? { data: outcome.data } : {}),
  };
  return CallToolResultSchema.parse({
    isError: outcome.isError,
    structuredContent,
    content: [
      { type: "text", text: JSON.stringify(structuredContent) },
      ...(outcome.content ?? []),
    ],
    ...(outcome._meta === undefined ? {} : { _meta: outcome._meta }),
  });
}
