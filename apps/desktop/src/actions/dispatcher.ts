import type { AcceptPreflight, ChangeSummary as Change } from "../types/change";
import type { ActionExecution } from "../types/action";
import { ERROR_CODES } from "../lib/errorCatalog";
import { reportError } from "../lib/errorReporting";
import type { CardActionFeedback } from "../features/projects/cardActionFeedback";

export type ActionIntent =
  | { key: "actionExecutionNext"; execution: ActionExecution }
  | { key: "approveAndRun"; change: Change }
  | { key: "acceptChange"; change: Pick<Change, "projectId" | "id" | "revision">; preflight: AcceptPreflight; preparationId?: string }
  | { key: "previewCapture" };

type ActionIntentOf<K extends ActionIntent["key"]> = Extract<ActionIntent, { key: K }>;
export type ActionHandlers = {
  [K in ActionIntent["key"]]: (intent: ActionIntentOf<K>, feedback?: CardActionFeedback) => void | Promise<void>;
};

export type ActionDiagnostic = {
  key: ActionIntent["key"];
  phase: "published" | "handled" | "failed";
  occurredAtMs: number;
  errorCode?: number;
  detail?: string;
};

function emitDiagnostic(diagnostic: ActionDiagnostic) {
  if (typeof window !== "undefined") {
    window.dispatchEvent(new CustomEvent<ActionDiagnostic>("sdable-action-diagnostic", { detail: diagnostic }));
  }
}

export function createTypedActionDispatcher(handlers: ActionHandlers) {
  return async (intent: ActionIntent, feedback?: CardActionFeedback): Promise<void> => {
    const occurredAtMs = Date.now();
    emitDiagnostic({ key: intent.key, phase: "published", occurredAtMs });
    try {
      const handler = handlers[intent.key] as (value: ActionIntent, feedback?: CardActionFeedback) => void | Promise<void>;
      await handler(intent, feedback);
      emitDiagnostic({ key: intent.key, phase: "handled", occurredAtMs: Date.now() });
    } catch (reason) {
      reportError(reason);
      emitDiagnostic({
        key: intent.key,
        phase: "failed",
        occurredAtMs: Date.now(),
        errorCode: typeof reason === "object" && reason && "code" in reason && typeof reason.code === "number"
          ? reason.code
          : ERROR_CODES.internalCommandFailed,
        detail: reason instanceof Error ? reason.message : String(reason),
      });
      throw reason;
    }
  };
}
