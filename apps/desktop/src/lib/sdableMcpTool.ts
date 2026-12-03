type ToolPart = {
  arguments?: string | null;
  toolData?: { name?: string } | null;
};

export function sdableMcpToolName(item: ToolPart): string | null {
  if (item.arguments) {
    try {
      const payload = JSON.parse(item.arguments) as unknown;
      if (payload && typeof payload === "object" && !Array.isArray(payload)) {
        const server = "server" in payload && typeof payload.server === "string" ? payload.server : null;
        const tool = "tool" in payload && typeof payload.tool === "string" ? payload.tool : null;
        if (server === "sdable" && tool) return tool;
      }
    } catch {  }
  }

  const name = item.toolData?.name;
  if (name?.startsWith("mcp.sdable.")) return name.slice("mcp.sdable.".length);
  if (name?.startsWith("mcp__sdable__")) return name.slice("mcp__sdable__".length);
  return null;
}

export function sdableMcpToolArguments(item: ToolPart): Record<string, unknown> | null {
  const tool = sdableMcpToolName(item);
  if (!tool || !item.arguments) return null;
  try {
    const value: unknown = JSON.parse(item.arguments);
    if (!value || typeof value !== "object" || Array.isArray(value)) return null;
    const outer = value as Record<string, unknown>;
    const input = outer.server === "sdable" && outer.tool === tool ? outer.arguments : outer;
    return input && typeof input === "object" && !Array.isArray(input)
      ? input as Record<string, unknown> : null;
  } catch { return null; }
}
