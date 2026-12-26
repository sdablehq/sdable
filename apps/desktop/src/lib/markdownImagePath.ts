// Convert only local file destinations before Markdown's normal URL filtering.
// Never pass a file: URL (or a network authority) to the WebView.
export function localImageDestination(value: string): string {
  // A drive letter is parsed as a URL scheme by Markdown's normal filter.
  // Carry local drive paths as /C:/... until the host-bound path is decoded.
  if (/^[a-z]:(?:\/|%5c|\\)/i.test(value)) return "/" + value;
  if (!/^file:/i.test(value)) return value;
  return /^file:(?:\/\/(?:localhost)?)?(\/(?!\/).*)$/i.exec(value)?.[1] ?? "";
}

export function imagePath(src: string): string | null {
  try {
    const path = decodeURIComponent(src.split(/[?#]/, 1)[0] ?? "");
    if (/^\/?[a-z]:[\\/]/i.test(path)) {
      const drivePath = path.replace(/^\//, "").replaceAll("\\", "/");
      return /[:\x00-\x1f]/.test(drivePath.slice(2)) || drivePath.startsWith("//", 2) ? null : drivePath;
    }
    if (!path || /^(?:[a-z][\w+.-]*:|\/\/)|[\\\x00-\x1f]/i.test(path)) return null;
    return path;
  } catch {
    return null;
  }
}
