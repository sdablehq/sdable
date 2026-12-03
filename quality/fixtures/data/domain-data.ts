import type { Change } from "@desktop/types/change";
import type { ChangeProjection, ChangeRuntimeView } from "@desktop/types/projection";
import type { ActionExecution } from "@desktop/types/action";
import type { AgentSession, AgentTurn } from "@desktop/types/session";

export function changeFixture(input: Pick<Change, "id" | "projectId" | "stage"> & Partial<Change>): Change {
  return {
    title: "Fixture change", createdAtMs: 1, stageEnteredAtMs: 1,
    executionState: "idle", revision: 1, attemptId: null, description: "",
    specKeys: [], specImpacts: [], requirementKeys: [], requirements: [],
    principleKeys: [], contextChangeIds: [], destinationRef: null,
    frozenDefinition: null, candidateBasis: null, openSpecChangeName: null,
    workspace: { id: null, state: "planned", baseRef: null, baseHead: null, revision: 1 },
    observation: null, definitionFingerprint: null, predecessorChangeId: null,
    ...input,
  };
}

export function changeRuntimeFixture(input: Pick<ChangeRuntimeView, "state"> & Partial<ChangeRuntimeView>): ChangeRuntimeView & Pick<ChangeProjection, "actionExecutions" | "actionApplicability"> {
  return {
    actionExecutions: [],
    actionApplicability: [],
    workspacePath: null, integrity: { status: "healthy" },
    attempt: null,
    capabilities: {
      editDraft: { status: "notApplicable" }, editRuntimeSelection: { status: "notApplicable" },
      materializeDefinition: { status: "notApplicable" }, approveAndRun: { status: "notApplicable" },
      stop: { status: "notApplicable" }, resume: { status: "notApplicable" },
      remove: { status: "notApplicable" }, rework: { status: "notApplicable" },
      accept: { status: "notApplicable" }, recoverAccept: { status: "notApplicable" },
      completeAccept: { status: "notApplicable" }, delete: { status: "notApplicable" },
      beginImplementation: { status: "notApplicable" }, requestReady: { status: "notApplicable" },
      reportBlocker: { status: "notApplicable" },
    },
    acceptProgress: null, acceptExecution: null, ...input,
  };
}

export function actionExecutionFixture(input: Pick<ActionExecution, "id" | "projectId" | "kind" | "status"> & Partial<ActionExecution>): ActionExecution {
  return {
    domain: "change", actor: { kind: "human" }, title: "Fixture action",
    presentation: "inline", startedAtMs: 1, updatedAtMs: 1, deadlineAtMs: 0,
    resultSourceTurnId: null, steps: [], outputs: [], recoverable: false,
    revision: 1, ...input,
  };
}

export function agentSessionFixture(input: Pick<AgentSession, "id" | "projectId" | "adapter" | "status"> & Partial<AgentSession>): AgentSession {
  return {
    sessionSpace: "changes", subject: null, contextChangeIds: [], createdStage: null,
    attemptId: null, title: null, model: null, reasoningEffort: null,
    serviceTier: null, revision: 1, lastError: null, providerSessionId: null,
    providerWorkspace: null, lastReadSequence: null, ...input,
  };
}

export function agentTurnFixture(input: Pick<AgentTurn, "id" | "sessionId" | "eventId" | "status" | "phase"> & Partial<AgentTurn>): AgentTurn {
  return {
    model: null, reasoningEffort: null, serviceTier: null, actionExecutionId: null,
    permissionMode: null, inputFingerprint: null, outcome: null,
    providerTurnId: null, startedAtMs: 1, finishedAtMs: null, error: null,
    revision: 1, ...input,
  };
}

export function messagePartFixture(input: Pick<import("@desktop/types/session").SessionMessagePart, "id" | "kind" | "status"> & Partial<import("@desktop/types/session").SessionMessagePart>): import("@desktop/types/session").SessionMessagePart {
  return { text: "", toolName: null, arguments: null, argumentsTruncated: false,
    result: null, resultTruncated: false, actionExecutionId: null, ...input };
}

export function sessionEventFixture(input: Pick<import("@desktop/types/session").SessionEvent, "eventId" | "sequence" | "kind"> & Partial<import("@desktop/types/session").SessionEvent>): import("@desktop/types/session").SessionEvent {
  return { content: "", parts: [], ...input };
}

export function agentProbeFixture(input: Pick<import("@desktop/types/session").AgentProbe, "id"> & Partial<import("@desktop/types/session").AgentProbe>): import("@desktop/types/session").AgentProbe {
  return { name: input.id, runtimeContract: "acp", state: "ready", executablePath: null,
    version: null, account: null, accountSignedIn: false, accountAuthenticationChecked: false,
    accountAuthenticationDetail: null, apiKeyStored: false, authenticated: false,
    authMethod: null, chatCapable: true, customPath: false, detail: null, ...input };
}

export function agentConfigurationFixture(input: Partial<import("@desktop/types/session").AgentConfiguration> = {}): import("@desktop/types/session").AgentConfiguration {
  return { revision: null, customAgents: [], runtimeSelections: {}, authenticationSelections: {}, preferredAgents: [], ...input };
}

export function agentModelFixture(input: Pick<import("@desktop/types/session").AgentModelOption, "id" | "name"> & Partial<import("@desktop/types/session").AgentModelOption>): import("@desktop/types/session").AgentModelOption {
  const model = { description: null, isDefault: false, inputModalities: ["text"],
    defaultReasoningEffort: null, supportedReasoningEfforts: [], defaultServiceTier: null,
    supportedServiceTiers: [], ...input };
  return { ...model, imageInput: input.imageInput ?? { accepted: model.inputModalities.includes("image"), reason: null } };
}

export function agentDefinitionFixture(input: Pick<import("@desktop/types/session").AgentIntegrationDefinition, "adapter" | "name" | "mode"> & Partial<import("@desktop/types/session").AgentIntegrationDefinition>): import("@desktop/types/session").AgentIntegrationDefinition {
  return { runtimeOptions: [], authenticationOptions: [], connectionProtocol: null, steering: "unverified", ...input };
}

export function agentMetadataEntryFixture(input: Pick<import("@desktop/types/session").AgentMetadataEntry, "adapter" | "probe"> & Partial<import("@desktop/types/session").AgentMetadataEntry>): import("@desktop/types/session").AgentMetadataEntry {
  return { runtimeFingerprint: { agent: input.adapter, runtime: "acp" }, models: [],
    executablePath: "/fixture/agent", version: "1", versionMajor: 1, validatedAtMs: 1, ...input };
}

export function agentConnectionLayersFixture(input: Pick<import("@desktop/types/session").AgentConnectionLayers, "adapter" | "nextAction"> & Partial<import("@desktop/types/session").AgentConnectionLayers>): import("@desktop/types/session").AgentConnectionLayers {
  return { checks: [], runtimeSelection: "system", authenticationSelection: "account", node: {state:"ready", version:"v24", detail:null},
    availability: {state:"available", detail:null, repair:null, options:[]},
    install: {state:"ready", detail:null, version:null},
    authentication: {state:"ready", detail:null, methods:[]},
    connection: {state:"connected", detail:null, version:null},
    capability: {state:"ready", detail:null, version:null},
    maintenance: {action:null, detail:null}, ...input };
}

export function acceptPreflightFixture(input: Pick<import("@desktop/types/change").AcceptPreflight,"projectId"|"changeId"|"revision"|"eligible"|"operation"> & Partial<import("@desktop/types/change").AcceptPreflight>): import("@desktop/types/change").AcceptPreflight {
  return {checks:[],writerHolder:null,openspecValidation:null,basisChanges:null,acceptanceBasis:null,finalCommitMessage:null,
    blockers:[],attemptId:null,candidateBasis:null,destinationRef:null,destinationObservation:null,
    worktreeObservation:null,openspec:{checks:[],node:{available:true,supported:true,command:"node",version:"v24",minimumVersion:"22.20.0",source:"fixture",npm:null},executionBasis:null,nodeCandidates:[],nodeSelection:"automatic",cliAvailable:true,cliPath:"/fixture/openspec",cliVersion:"1"},...input};
}

export function agentConnectorUpdateFixture(input: Pick<import("@desktop/types/session").AgentConnectorUpdateState,"adapter"|"state"> & Partial<import("@desktop/types/session").AgentConnectorUpdateState>): import("@desktop/types/session").AgentConnectorUpdateState {
  return {checkedAt:null,candidate:null,detail:null,diagnostic:null,...input};
}
