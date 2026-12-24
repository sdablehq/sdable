import { z } from "zod";

const pixel = z.number().min(-1e8).max(1e8);
const size = pixel.nonnegative();
const point = z.object({ x: pixel, y: pixel });
const rect = point.extend({ width: size, height: size });
const token = z.number().int().min(0).max(0xffffffff);
const step = z.tuple([z.string().regex(/^[a-z][a-z0-9-]{0,30}$/), z.number().int().positive().max(1e7)]);

export const webAnchor = z.object({
  kind: z.literal("web"),
  route: token,
  identity: token,
  instance: token,
  unique: z.boolean(),
  path: z.array(step).min(1).max(16),
  scroll: point,
  space: z.enum(["element", "document", "scroller"]),
  region: rect,
});
export type WebAnchor = z.infer<typeof webAnchor>;
export const annotationCapture = z.object({
  entry: z.string(),
  capturedAt: z.number().int().nonnegative(),
  area: rect,
  anchor: webAnchor.optional().catch(undefined),
});
export type AnnotationCapture = z.infer<typeof annotationCapture>;
export type Area = AnnotationCapture["area"];
export const projection = z.object({
  width: size.positive(),
  height: size.positive(),
  regions: z.array(rect.nullable()),
});

export type Projection = z.infer<typeof projection>;

export function locationHint(anchor?: WebAnchor) {
  if (!anchor) return "";
  const { scroll, path } = anchor;
  const parts = path.map(([tag, index]) => tag + ":nth-child(" + index + ")");
  return "scroll(" + scroll.x + ", " + scroll.y + ") · " + parts.join(" > ");
}
