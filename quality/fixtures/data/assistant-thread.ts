import type { ComponentProps } from "react";
import type { AssistantThread } from "@desktop/features/chat/AssistantThread";

type Props = ComponentProps<typeof AssistantThread>;
function unexpected(): never { throw new Error("Unconfigured AssistantThread fixture callback"); }

export function assistantThreadFixtureProps(overrides: Partial<Props> = {}): Props {
  return {
    emptyLabel: "emptyLabel", inputPlaceholder: "inputPlaceholder", sendLabel: "sendLabel",
    planLabel: "planLabel", toolRunningLabel: "toolRunningLabel",
    toolCompleteLabel: "toolCompleteLabel", stopLabel: "stopLabel", editLabel: "editLabel",
    editCancelLabel: "editCancelLabel", agentLabel: "agentLabel", reasoningEffortLabel: "reasoningEffortLabel",
    speedLabel: "speedLabel", standardSpeedLabel: "standardSpeedLabel", fastSpeedLabel: "fastSpeedLabel",
    permissionModeLabel: "permissionModeLabel", requestApprovalLabel: "requestApprovalLabel",
    approveForMeLabel: "approveForMeLabel", fullAccessLabel: "fullAccessLabel",
    attachmentLabel: "attachmentLabel", removeAttachmentLabel: "removeAttachmentLabel", copyLabel: "copyLabel",
    events: [], locale: "zh-CN", composerIdentity: "fixture", composerKey: "fixture-input", agents: [], agent: "", onAgentChange: unexpected,
    permissionMode: "requestApproval", onPermissionModeChange: unexpected,
    ...overrides,
  };
}
