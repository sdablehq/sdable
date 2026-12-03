import { planRecord } from "../../../../../apps/desktop/src/features/chat/definitionPlanTestFixtures.ts";
import { render } from "vitest-browser-react/pure";
import { useProjectScope, useProjectData } from "@desktop/state/project/useProjectStore";
import { historyIdentity, publishHistory } from "@desktop/state/project/sessionState";
import { readDefinitionMaterials } from "@desktop/lib/desktop";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments } from "../../../../fixtures/tauri/browser-ipc.ts";
import type { AgentEventPage, DefinitionSaveCommand, DefinitionSaveResult } from "@desktop/types/session";
import { agentSessionFixture, actionExecutionFixture } from "../../../../fixtures/data/domain-data.ts";
import { projectEntryModelFixture } from "../../../application/fixtures/project-entry-model.ts";
import { projectEntryLifecycleActionsFixture, projectEntryProjectActionsFixture } from "../../../application/fixtures/project-entry-actions.ts";
import { useState } from "react";
import { useProjectEntrySessionActions } from "@desktop/features/projects/useProjectEntrySessionActions";
import { locales } from "@desktop/i18n/locales";
import { useDefinitionRecovery } from "@desktop/features/chat/useDefinitionRecovery";
import { DefinitionRecoveryContent } from "@desktop/features/chat/DefinitionRecoveryContent";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { PlanConfirmationCard } from "@desktop/features/chat/PlanConfirmationCard";
declare const window: Window & {
  calls: { command: string; args: Record<string, unknown> }[];
  rejectRequest: boolean; accepted: boolean; failStatusLookup: boolean; admittedTurns: {id:string}[]; lastAdjustmentTurnId: string | null;
  releaseSubmission: () => void; recordAdmission: () => void;
  setCardMounted: (mounted: boolean) => void;
};
export function mountFixture(container: HTMLElement, search: string) {

const session = agentSessionFixture({ id: "session", projectId: "project", status: "connected", adapter: "codex" });
const savedCommand: DefinitionSaveCommand = {
  commandId: "save", eventId: "human",   lastError: null, basis: { changeRevision: 1, workspaceHead: "head" },
  proposal: { eventId: "proposal", fingerprint: "proposal:fixture",
    review: { version: 1, locale: "en-US", description: "Exact target",
      documents: { proposal: "## Why\nReason", design: "## Context\nDesign", tasks: "- [ ] Work", specs: [] } } },
  actionExecutionId: "action", changeId: "created",
};
const completedAction = actionExecutionFixture({ id: "action", projectId: "project", kind: "defineChange", status: "completed" });
window.calls = [];
window.rejectRequest = true;
window.accepted = false;
window.failStatusLookup = false;
window.admittedTurns=[];
window.lastAdjustmentTurnId=null;
const page = (): AgentEventPage => ({
  messages: [], messageRevisions: {}, beforeCursor: null, hasMore: false,
  historySnapshotGeneration: 1, history: { kind: "loaded" }, governanceEvents: [],
  governanceReadThroughSequence: null, definitionSaveResults: [],
  definitionSaveCommands: window.accepted ? [savedCommand] : [],
  definitionPlans: [planRecord("plan:fixture", "proposal", { currentProposalEventId: window.accepted ? null : "proposal" })],
});
const savedResult = (completed: boolean): DefinitionSaveResult => ({
  planId: "plan:fixture", ownerActive: false,
  command: savedCommand, action: completed ? completedAction : null,
  result: completed ? { status: "completed", actionExecutionId: "action", changeRevision: 1,
    definitionFingerprint: "proposal:fixture", requirements: [], valid: true } : null,
  createdChange: null, error: null,
});
mockIPC(async (command, payload) => {
  const args = ipcArguments(payload);
  window.calls.push({ command, args });
  if (command === "get_definition_save_command") return window.accepted ? savedResult(false) : null;
  if (command === "read_definition_materials") return page();
  if (command === "list_agent_turns") { if (window.failStatusLookup) throw new Error("status lookup unavailable"); return window.admittedTurns; }
  if (command === "confirm_definition_review" || command === "send_agent_message") {
    if (command === "send_agent_message") window.lastAdjustmentTurnId = String(args.turnId);
    await new Promise<void>(resolve => { window.releaseSubmission = resolve; });
    if (window.rejectRequest) return { code: 90001, message: "Operation failed", data: { technicalDetail: "Definition admission rejected exactly" } };
    window.accepted = true;
    if (command === "send_agent_message") window.admittedTurns=[{id:String(args.turnId)}];
    return command === "send_agent_message" ? { session, transcript: page() } : savedResult(true);
  }
  throw new Error("Unexpected command: " + command);
}, { shouldMockEvents: true });
function Parent() {
  const projectScope = useProjectScope("project");
  const historyKey = historyIdentity(session);
  const proposalId = useProjectData("project", data => data.sessions.histories[historyKey]
    ? data.sessions.histories[historyKey]!.definitionPlans?.[0]?.currentProposalEventId ?? null : "proposal");
  const setProposalId = (id: string | null) => publishHistory(projectScope, historyKey, current => ({ ...current, definitionPlans: [planRecord("plan:fixture", "proposal", { currentProposalEventId: id })] }));
  window.recordAdmission = () => { window.accepted = true; setProposalId(null); };
  const model = projectEntryModelFixture({
    projectScope, selectedProjectIdRef: { current: session.projectId },
    locale: "en-US", t: locales["en-US"], selectedProject: null,
    selectedChatSession: session, definitionPlans: [planRecord("plan:fixture", "proposal", { currentProposalEventId: proposalId })],
    chatEvents: [], selectedChatSessionIdRef: { current: session.id },
    agentMetadata: {configurationRevision:"fixture", definitions: [], entries: {}, conversationAvailable: { codex: search !== "?unavailable" } },
    sessionHasActiveTurn: () => false, beginAgentTurn: () => {}, finishAgentTurn: () => {}, setChatStartError: () => {},
    refreshDefinitionMaterials: async () => { setProposalId((await readDefinitionMaterials(session.id)).definitionPlans?.[0]?.currentProposalEventId ?? null); return null; },
  });
  const scope = { ...model, ...projectEntryLifecycleActionsFixture(), ...projectEntryProjectActionsFixture(),
    getAgentPermissionMode: () => search === "?unavailable" ? null : "requestApproval" as const };
  const actions = useProjectEntrySessionActions(scope);
  return proposalId
    ? <PlanConfirmationCard identity="fixture:definition-confirmation:proposal" locale="en-US" onSubmit={(content, approved) => actions.submitPlanConfirmation("plan:fixture", "proposal", "proposal:fixture", content, { model: "", reasoningEffort: null, serviceTier: null }, approved)} />
    : <p>Card dismissed</p>;
}
function RecoveryParent() {
  const projectScope = useProjectScope("project");
  const [completed, setCompleted] = useState(false);
  const [mounted, setMounted] = useState(true);
  window.setCardMounted = setMounted;
  window.accepted = true;
  const recovery = useDefinitionRecovery("en-US", async () => { if (!window.rejectRequest) setCompleted(true); }, projectScope);
  return mounted && !completed && search !== "?recovery-unproven" && <DefinitionRecoveryContent sessionId="session" command={savedCommand}
    locale="en-US" feedback={recovery.feedback} onResume={recovery.resume} />;
}
return render(<ErrorNotifications>{search.startsWith("?recovery") ? <RecoveryParent /> : <Parent />}</ErrorNotifications>, { container });
}
