import type { AgentPermissionMode } from "./session.ts";
import type { SessionContextEnvelope } from "./sessionContext.ts";

export type SessionMessageInput = {
  structured?: import("./structuredInput.ts").StructuredInput;
  model: string;
  reasoningEffort: string | null;
  serviceTier: string | null;
  content: string;
  images: string[];
  imageOffsets?: number[];
  outputLocale: SessionContextEnvelope["outputLocale"];
  permissionMode: AgentPermissionMode;
};

export type MessageAdmissionResult = {
  outcome: "queued" | "steered" | "promptRequired" | "uncertain";
  diagnostic?: string;
};
