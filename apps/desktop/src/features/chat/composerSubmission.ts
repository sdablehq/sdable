import { isNotAdmitted, notAdmittedMessage } from "../../lib/lifecycleResult.ts";
export type AgentSubmissionResult = (
  | { kind: "accepted" }
  | { kind: "admission-failed"; reason?: string; error?: unknown }
  | { kind: "execution-failed"; sessionId?: string; admitted?: boolean; error?: unknown }
) & { queueSubmission?: { sessionId: string; turnId: string }; draftSubmission?: { draftId: string; turnId: string } };

export type AgentSubmissionFailure = Exclude<AgentSubmissionResult, { kind: "accepted" }>;

export function classifyLifecycleSubmission(reason: unknown, locale: string): AgentSubmissionFailure | null {
  return isNotAdmitted(reason) ? { kind: "admission-failed", reason: notAdmittedMessage(locale), error: reason } : null;
}

export function classifyDurableAgentSubmission(
  turnId: string,
  turns: readonly { id: string }[],
  sessionId?: string,
): AgentSubmissionFailure {
  return turns.some((turn) => turn.id === turnId)
    ? { kind: "execution-failed", admitted: true, ...(sessionId ? { sessionId } : {}) }
    : { kind: "admission-failed" };
}

export type ComposerSubmissionSnapshot = {
  composerIdentity: string;
  draft: string;
  draftRevision: number;
  composerRevision: number;
};

export type ComposerSubmissionState = ComposerSubmissionSnapshot & {
  hasAttachments: boolean;
};

export function shouldRestoreComposerDraft(
  result: AgentSubmissionResult,
  snapshot: ComposerSubmissionSnapshot,
  current: ComposerSubmissionState,
) {
  return result.kind === "admission-failed"
    && snapshot.composerIdentity === current.composerIdentity
    && snapshot.draftRevision === current.draftRevision
    && snapshot.composerRevision === current.composerRevision
    && current.draft === ""
    && !current.hasAttachments;
}
