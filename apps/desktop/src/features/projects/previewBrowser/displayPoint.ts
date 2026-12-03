import type { PreviewBrowserViewport } from "@sdable/preview-contracts/browser-protocol";

type DisplayRect = Pick<DOMRect, "left" | "top" | "width" | "height">;

export function displayPoint(
  rect: DisplayRect,
  viewport: PreviewBrowserViewport,
  clientX: number,
  clientY: number,
  clampToViewport = false,
): { x: number; y: number } | null {
  if (rect.width <= 0 || rect.height <= 0 || viewport.width <= 0 || viewport.height <= 0) return null;
  const scale = Math.min(rect.width / viewport.width, rect.height / viewport.height);
  const left = rect.left + (rect.width - viewport.width * scale) / 2;
  const top = rect.top + (rect.height - viewport.height * scale) / 2;
  const x = (clientX - left) / scale;
  const y = (clientY - top) / scale;
  if (!clampToViewport && (x < 0 || x >= viewport.width || y < 0 || y >= viewport.height)) return null;
  return {
    x: Math.max(0, Math.min(viewport.width - 1, x)),
    y: Math.max(0, Math.min(viewport.height - 1, y)),
  };
}
