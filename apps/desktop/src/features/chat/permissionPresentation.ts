import type { PermissionOption, PermissionOptionPresentation, PermissionToolCall } from "../../types/agentInteraction";

function object(value: unknown): Record<string, unknown> {
  return value && typeof value === "object" && !Array.isArray(value) ? value as Record<string, unknown> : {};
}

function text(value: unknown): string | null {
  return typeof value === "string" && value.trim() ? value : null;
}

function contentText(value: unknown): string[] {
  if (!Array.isArray(value)) return [];
  return value.flatMap(item => {
    const block = object(item);
    const content = object(block.content);
    const value = text(block.type === "text" ? block.text : content.type === "text" ? content.text : null);
    return value ? [value] : [];
  });
}

export type PermissionPresentation = { source: string | null; body: string[]; sections: [string, string][] };

export function permissionPresentation(call: PermissionToolCall, meta: unknown): PermissionPresentation {
  const projected = object(meta).sdablePermissionPresentation as PermissionPresentation | undefined;
  if (projected) return projected;
  const content = contentText(call.content);
  const title = text(call.title);
  const locations = Array.isArray(call.locations) ? call.locations.flatMap(value => {
    const location = object(value);
    const path = text(location.path);
    return path ? [`${path}${typeof location.line === "number" ? `:${location.line}` : ""}`] : [];
  }) : [];
  return { source: null, body: content.length ? [...new Set(content)] : title ? [title] : [], sections: locations.length ? [["path", locations.join("\n")]] : [] };
}

export function permissionOptions(options: readonly PermissionOption[], meta: unknown, zh: boolean) {
  const presentation = object(meta).sdablePermissionOptions as PermissionOptionPresentation[] | undefined;
  if (!presentation) return { known: false, options: options.map(option => ({ option, label: option.name, description: text(option.description), role: "default" as const })) };
  const byId = new Map(options.map(option => [option.optionId, option]));
  return { known: true, options: presentation.map(display => {
    const option = byId.get(display.optionId)!;
    return { option, label: zh ? display.labelZh : display.labelEn, description: display.description ?? text(option.description), role: display.role };
  }) };
}
