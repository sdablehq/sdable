export function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

export function failureMessage(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

export function failureProperty(reason: unknown, key: string): unknown {
  return reason !== null && typeof reason === "object" && key in reason
    ? Reflect.get(reason, key)
    : undefined;
}
