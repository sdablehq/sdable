import type { SessionMessageInput } from "@desktop/lib/desktop";
import { isRecord } from "../../../../contracts/value";

export function messageInput(
  content: string,
  images: string[] = [],
): SessionMessageInput {
  return {
    content,
    images,
    model: "m",
    reasoningEffort: null,
    serviceTier: null,
    outputLocale: "en-US",
    permissionMode: "requestApproval",
  };
}

export function readMessageInput(value: unknown): SessionMessageInput {
  if (
    !isRecord(value) ||
    typeof value.content !== "string" ||
    !Array.isArray(value.images) ||
    !value.images.every(
      (image): image is string => typeof image === "string",
    ) ||
    typeof value.model !== "string" ||
    (value.reasoningEffort !== null &&
      typeof value.reasoningEffort !== "string") ||
    (value.serviceTier !== null && typeof value.serviceTier !== "string") ||
    (value.outputLocale !== "en-US" && value.outputLocale !== "zh-CN") ||
    (value.permissionMode !== "requestApproval" &&
      value.permissionMode !== "approveForMe" &&
      value.permissionMode !== "fullAccess")
  )
    throw new Error("Invalid SessionMessageInput fixture payload");
  return {
    content: value.content,
    images: value.images,
    model: value.model,
    reasoningEffort: value.reasoningEffort,
    serviceTier: value.serviceTier,
    outputLocale: value.outputLocale,
    permissionMode: value.permissionMode,
  };
}
