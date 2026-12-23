import { isNotAdmitted } from "./lifecycleResult.ts";
import { isAppResponse } from "./appResponse.ts";

type RecordValue = Record<string, unknown>;
const object = (value: unknown): RecordValue | null => value !== null && typeof value === "object" && !Array.isArray(value) ? value as RecordValue : null;

function decode(result: string | null): { value: RecordValue | null; failure: unknown | null } | null {
  if (!result) return null;
  try {
    let value = object(JSON.parse(result));
    if (!value) return null;
    if (("error" in value || "result" in value)
      && Object.keys(value).every(key => ["result", "error", "id", "jsonrpc"].includes(key))) {
      if (value.error != null) return { value: null, failure: value.error };
      value = object(value.result);
      if (!value) return null;
    }
    const envelope = value;
    if ("structuredContent" in envelope || "content" in envelope) {
      if (envelope.structuredContent != null) value = object(envelope.structuredContent);
      else {
        const content = envelope.content;
        value = Array.isArray(content) && content.length >= 1 && content[0]?.type === "text" && typeof content[0].text === "string"
          ? object(JSON.parse(content[0].text)) : null;
      }
    }
    // ACP can omit isError. Sdable's receipt has a descriptive message
    // (e.g. "Context batch read") and its payload under data.
    const mcpReceipt = envelope.isError === undefined && value && ("data" in value || value.message === "success")
      && ("structuredContent" in envelope || "content" in envelope);
    if ((typeof envelope.isError === "boolean" || mcpReceipt) && typeof value?.message === "string") {
      return envelope.isError
        ? { value: null, failure: envelope }
        : { value: object(value.data), failure: null };
    }
    if (isNotAdmitted(value)) return { value: null, failure: value };
    if (isAppResponse(value) && value.code !== 0) return { value: null, failure: value };
    return envelope.isError === true ? { value: null, failure: envelope } : { value, failure: null };
  } catch {
    try {
      const value = object(JSON.parse(result));
      const envelope = value && "result" in value ? object(value.result) : value;
      return envelope?.isError === true ? { value: null, failure: envelope } : null;
    } catch { return null; }
  }
}

export function sdableToolResult(result: string | null): RecordValue | null {
  return decode(result)?.value ?? null;
}

export function agentToolFailure(result: string | null): unknown | null {
  const failure = decode(result)?.failure ?? null;
  return isNotAdmitted(failure) ? null : failure;
}
