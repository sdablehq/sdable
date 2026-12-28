// Convert only local file destinations before Markdown's normal URL filtering.
// Never pass a file: URL (or a network authority) to the WebView.
export function localImageDestination(value: string): string {
  if (!/^file:/i.test(value)) return value;
  return /^file:(?:\/\/(?:localhost)?)?(\/(?!\/).*)$/i.exec(value)?.[1] ?? "";
}

export function imagePath(src: string): string | null {
  try {
    const path = decodeURIComponent(src.split(/[?#]/, 1)[0] ?? "");
    if (!path || /^(?:[a-z][\w+.-]*:|\/\/)|[\\\x00-\x1f]/i.test(path)) return null;
    return path;
  } catch {
    return null;
  }
}
