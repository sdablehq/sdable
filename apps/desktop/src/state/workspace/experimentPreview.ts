import { z } from "zod";
import { annotationCapture } from "../../lib/annotations/capture";

const note = z.object({
  revision: z.number().int(),
  id: z.string(),
  scene: z.string(),
  text: z.string(),
  locator: z.string(),
  capture: annotationCapture.optional().catch(undefined),
  point: z.object({ x: z.number(), y: z.number() }),
  screen: z.object({ width: z.number().positive(), height: z.number().positive() }),
});
const request = z.object({
  origin: z.string(),
  revision: z.number().int(),
  session: z.string().optional(),
  turnId: z.string().optional(),
  phase: z.enum(["sending", "sent", "running", "finished", "unknown"]),
});
const preview = z.object({
  annotations: z.record(z.string(), z.object({ rows: z.array(note), open: z.boolean() })),
  drafts: z.record(z.string(), z.string()).default({}),
  recipients: z.record(z.string(), z.string()),
  requests: z.record(z.string(), request.optional()),
});

export type PreviewNote = z.infer<typeof note>;
export type EditRequest = z.infer<typeof request>;
export type ExperimentPreview = z.infer<typeof preview>;
export const emptyPreview = (): ExperimentPreview => ({ annotations: {}, drafts: {}, recipients: {}, requests: {} });
export const previewKey = (project: string) => "sdable:experiment-preview:v1:" + project;
export type PreviewStorage = () => Pick<Storage, "getItem" | "setItem" | "removeItem">;

export function restorePreview(storage: PreviewStorage, project: string) {
  try {
    const raw = storage().getItem(previewKey(project));
    if (!raw) return emptyPreview();
    const result = preview.parse(JSON.parse(raw));
    for (const [id, entry] of Object.entries(result.requests)) {
      if (!entry?.session) delete result.requests[id];
    }
    return result;
  } catch {
    return emptyPreview();
  }
}

export function savePreview(storage: PreviewStorage, project: string, value: ExperimentPreview) {
  try {
    const key = previewKey(project);
    const requests = Object.fromEntries(Object.entries(value.requests).filter(([, entry]) => entry?.session));
    const saved = { ...value, requests };
    if (Object.values(saved).some((group) => Object.keys(group).length)) storage().setItem(key, JSON.stringify(saved));
    else storage().removeItem(key);
    return true;
  } catch {
    return false;
  }
}
