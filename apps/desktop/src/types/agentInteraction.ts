import type { UserInputQuestion, UserInputResponse } from "./userInput.ts";
export type FormField = {
  type: "string" | "number" | "integer" | "boolean" | "array";
  minItems?: number;
  maxItems?: number;
  default?: string | number | boolean | string[];
  title: string;
  description?: string | null;
  enum?: string[] | null;
  minLength?: number | null;
  maxLength?: number | null;
  minimum?: number | null;
  maximum?: number | null;
};
export type FormSchema = { type: "object"; properties: Record<string, FormField>; required: string[] };
export type PermissionToolCall = { toolCallId: string; title?: string; kind?: string; content?: unknown; locations?: unknown; rawInput?: unknown; rawOutput?: unknown; _meta?: unknown; [key: string]: unknown };
export type PermissionOptionPresentation = { optionId: string; labelZh: string; labelEn: string; description?: string | null; role: "persistent" | "session" | "default" };
export type PermissionOption = { optionId: string; name: string; kind: string; [key: string]: unknown };
export type PermissionAttention = { requestId: string; projectId: string; parentSessionId: string; sessionId: string; turnId: string; title: string; parentTitle: string; sessionTitle: string };
export type SavedRevisionDecision = ElicitationResponse["action"] | "withdraw" | "notAdopted";
export type DefinitionRevisionProposal = import("./change.js").DefinitionRevisionProposal & {
  stage?: "Draft" | "Running" | "Ready";
  changeId?: string;
  basisStage?: "Draft" | "Frozen";
  preparedTitle?: string;
  decision?: SavedRevisionDecision;
  canContinueDraft?: boolean;
  resultStage?: "Draft" | "Running" | "Ready";
  actionable: boolean;
  observedChangeRevision?: number;
  unavailableReason: string | null;
};
export type AgentInteractionRequest = {
  requestId: string;
  projectId?: string | null;
  processed: boolean;
  expired?: boolean;
  parentSessionId?: string | null;
  sourceTitle?: string | null;
  sourceAgent?: string | null;
  historyText?: string | null;
  sourceAnchor?: { assistantEventId: string; afterPartId: string } | null;
  result?: unknown;
  continuation?: { commandId: string; turnId: string | null; error: unknown } | null;
  sessionId: string;
  turnId: string;
  turnStartedAtMs?: number | null;
  createdSequence?: number | null;
  revision: number;
  presentation: "modal" | "blocker";
  definitionProposal?: DefinitionRevisionProposal | null;
  payload:
    | { kind: "definitionRevision"; arguments: { proposalRevision: number; proposalFingerprint: string; submissionFingerprint: string; planId?: string; versionId?: string } }
    | { kind: "questions"; arguments: { questions: UserInputQuestion[] } }
    | { kind: "form"; arguments: { message: string; requestedSchema: FormSchema } }
    | { kind: "permission"; arguments: { toolCall: PermissionToolCall; options: PermissionOption[]; _meta?: unknown } }
    | { kind: "url"; arguments: { message: string; url: string } };
};
export type ElicitationResponse = { action: "accept" | "decline" | "cancel"; content: Record<string, string | number | boolean | string[]> | null };
export type PermissionResponse = { outcome: "selected"; optionId: string } | { outcome: "cancelled" };
export type AgentInteractionResponse = UserInputResponse | ElicitationResponse | PermissionResponse;
