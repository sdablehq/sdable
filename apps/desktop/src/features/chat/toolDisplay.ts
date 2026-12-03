export function parseToolArguments(value: string | null | undefined): Record<string, unknown> {
  if (!value) return {};
  try {
    const parsed: unknown = JSON.parse(value);
    return parsed && typeof parsed === "object" && !Array.isArray(parsed)
      ? parsed as Record<string, unknown>
      : { value: parsed };
  } catch {
    return { value };
  }
}

export type ToolPreview = { text: string; omittedChars: number };

export function boundedPreview(value: string, maxLines = 3, maxChars = 240): ToolPreview {
  if (!value) return { text: "", omittedChars: 0 };
  const limit = Math.min(value.length, maxChars);
  let newlines = 0;
  let end = 0;
  for (; end < limit; end += 1) {
    if (value.charCodeAt(end) === 10 && ++newlines >= maxLines) { end += 1; break; }
  }
  return { text: value.slice(0, end), omittedChars: value.length - end };
}
