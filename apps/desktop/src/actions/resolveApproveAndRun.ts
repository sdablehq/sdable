export type ApproveAndRunResolution =
  | { kind: "agentIntake" }
  | { kind: "execute" };

type ApproveAndRunResolutionInput = {
  executionIntentReady: boolean;
};

export function resolveApproveAndRun({ executionIntentReady }: ApproveAndRunResolutionInput): ApproveAndRunResolution {
  if (!executionIntentReady) return { kind: "agentIntake" };
  return { kind: "execute" };
}
