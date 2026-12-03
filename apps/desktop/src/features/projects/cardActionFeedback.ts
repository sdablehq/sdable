import type { AcceptPreflight } from "../../types/change";
import type { CapabilityDecision } from "../../types/projection";
import type { StartupCheckPresentation } from "./startupChecks";

export type CardActionProblem =
  | { kind: "failure"; reason: unknown; retry?: () => void }
  | { kind: "unsupported" }
  | { kind: "capability"; decision: CapabilityDecision }
  | { kind: "startup"; report: StartupCheckPresentation }
  | { kind: "accept"; preflight: AcceptPreflight };

export type CardActionFeedback = (problem: CardActionProblem) => void;
