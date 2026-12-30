import type { ChangeStage } from "./change.ts";

export type SessionStatus = "disconnected" | "connecting" | "connected" | "archived";
export type AgentPermissionMode = "requestApproval" | "approveForMe" | "fullAccess";
export type SessionSpace = "changes" | "specs" | "principles" | "guide" | "settings";
export type SessionSubject =
  | { kind: "change"; changeId: string }
  | { kind: "spec"; key: string }
  | { kind: "principle"; key: string };

export interface AgentSession {
  trigger?: import("./agentIntent.ts").AgentTrigger | null;
  id: string;
  parentSessionId?: string | null;
  delegatedFromTurnId?: string | null;
  delegatedTask?: string | null;
  delegatedOrder?: number | null;
  delegatedWorkspace?: string | null;
  projectId: string;
  sessionSpace: SessionSpace | null;
  subject: SessionSubject | null;
  contextChangeIds: string[];
  createdStage: ChangeStage | null;
  attemptId: string | null;
  adapter: string;
  title: string | null;
  model: string | null;
  reasoningEffort: string | null;
  serviceTier: string | null;
  status: SessionStatus;
  revision: number;
  lastError: string | null;
  providerSessionId: string | null;
  providerWorkspace: string | null;
  lastReadSequence: number | null;
}

export type SessionEventKind = "userMessage" | "humanCommand" | "assistantMessage" | "toolCall" | "toolResult" | "systemNotice";

export type SessionMessagePartKind = "text" | "reasoning" | "plan" | "toolCall" | "actionExecution" | "content";
export type SessionMessagePartStatus = "running" | "complete" | "failed" | "incomplete";

export type SessionMessagePhase = "commentary" | "finalAnswer";

export type SessionActivityKind = "thinking" | "reasoningSummary" | "approvalReview" | "contextCompaction";

export type SessionToolKind = "read" | "edit" | "delete" | "move" | "search" | "execute" | "think" | "fetch" | "switchMode" | "other" | "unknown";
export type SessionContentBlock =
  | { type: "image"; source: string }
  | { type: "audio" }
  | { type: "resourceLink"; name: string; uri: string }
  | { type: "resource"; uri: string; mimeType?: string | null; text?: string | null; image?: string | null };
export type SessionToolContent =
  | { type: "text"; text: string }
  | { type: "diff"; path: string; oldText: string | null; newText: string }
  | SessionContentBlock;
export type DefinitionReviewState = "validated" | "confirmed" | "historical";
export interface DefinitionReviewProjection {
  state: DefinitionReviewState;
  reason: string | null;
  diagnostics: unknown[];
  qualificationStale?: boolean;
}
export interface SessionToolData {
  name?: string;
  kind?: SessionToolKind;
  parentToolCallId?: string;
  content?: SessionToolContent[];
  locations?: { path: string; line?: number }[];
  contentTruncated?: boolean;
}

export interface SessionMessagePart {
  providerTurnId?: string | null;
  providerItemId?: string | null;
  activityKind?: SessionActivityKind | null;
  messagePhase?: SessionMessagePhase | null;
  id: string;
  kind: SessionMessagePartKind;
  text: string;
  content?: SessionContentBlock | null;
  toolName: string | null;
  toolData?: SessionToolData | null;
  arguments: string | null;
  argumentsTruncated: boolean;
  result: string | null;
  resultTruncated: boolean;
  actionExecutionId: string | null;
  status: SessionMessagePartStatus;
  displayRanges?: Partial<Record<AgentContentField, AgentContentRangeRef>>;
  presentationTextStart?: number;
}

export type AgentContentField = "text" | "arguments" | "result" | "content" | "image" | "toolData";

export interface AgentContentRangeRef {
  selection?: { startUtf16: number; endUtf16?: number };
  eventId: string;
  partId?: string | null;
  field: AgentContentField;
  index?: number | null;
  inlineBytes: number;
  totalBytes: number;
  upstreamTruncated: boolean;
  historySnapshotGeneration: number;
  revision: number;
}

export interface AgentPartWindow {
  eventId: string;
  start: number;
  total: number;
}

export interface AgentContentRange {
  sessionId: string;
  eventId: string;
  partId?: string | null;
  field: AgentContentField;
  index?: number | null;
  offset: number;
  nextOffset: number | null;
  totalBytes: number;
  value: string;
  upstreamTruncated: boolean;
  historySnapshotGeneration: number;
  revision: number;
}

export interface AgentPartPage {
  sessionId: string;
  eventId: string;
  historySnapshotGeneration: number;
  revision: number;
  start: number;
  total: number;
  hasMoreBefore: boolean;
  parts: SessionMessagePart[];
  contentRanges: AgentContentRangeRef[];
}

export type SessionMessageSource = "composer" | "sdable" | "delegated";

export interface PredefinedMessage {
  title: string;
  content: string;
}

export interface SessionProviderTurn {
  providerTurnId: string;
  startedAtMs: number | null;
  completedAtMs: number | null;
  durationMs: number | null;
}

export interface SessionEvent {
  images?: string[];
  imageOffsets?: number[];
  readonly steeringBoundary?: SteeringBoundary;
  readonly inputPositionUnverified?: boolean;
  source?: SessionMessageSource | null;
  eventId: string;
  sequence: number;
  kind: SessionEventKind;
  content: string;
  parts: SessionMessagePart[];
  providerTurnId?: string | null;
  providerDurationMs?: number | null;
  providerTurns?: SessionProviderTurn[];
  interrupted?: boolean;
  replacesEventId?: string | null;
  liveRevision?: number;
  partWindow?: AgentPartWindow;
  contentRange?: AgentContentRangeRef;
  imageRanges?: AgentContentRangeRef[];
}

export interface SteeringBoundary {
  userEventId: string;
  assistantEventId: string;
  parts: Array<{ partId: string; textOffsetUtf16: number }>;
}

export type AgentHistoryState =
  | { kind: "loaded" | "partial" | "notStarted" | "establishing" | "resumeOnly" }
  | { kind: "unavailable"; reason: string; retryable: boolean };

export interface AgentContextPreparation {
  eventId: string;
  kind: "contextCompaction";
}

export interface AgentInternalRetry {
  eventId: string;
  reason: string;
  attempt?: number;
  maxAttempts?: number;
  nextRetryAt?: string;
}

export type AgentInternalRetryObservation = Omit<AgentInternalRetry, "eventId">;

export interface DefinitionSaveCommand {
  canResume?: boolean;
  eventId: string;
  commandId: string;
  lastError: import("./errors.ts").AppResponse | null;
  proposal: { eventId: string; review: import("../lib/definitionReview.ts").DefinitionReview; fingerprint: string; materialCommit?: string };
  basis: { changeRevision: number; workspaceHead: string };
  actionExecutionId: string;
  changeId: string | null;
}

export interface DefinitionSaveResult {
  planId?: string | null;
  command: DefinitionSaveCommand;
  action: import("./action.ts").ActionExecution | null;
  result: { status: "completed"; actionExecutionId: string; changeRevision: number; definitionFingerprint: string; requirements: unknown[]; valid: true } | null;
  createdChange: { id: string; projectId: string; title: string; description: string; stage: "Draft" } | null;
  error: import("./errors.ts").AppResponse | null;
  ownerActive?: boolean;
}

export interface DraftCreationCommand {
  commandId: string;
  createdChange: { id: string; projectId: string; title: string; description: string; stage: string } | null;
  action: import("./action.ts").ActionExecution | null;
  definition: { status: "completed"; changeRevision: number; definitionFingerprint: string; requirements: unknown[]; valid: true; message?: string } | null;
  error: unknown;
}

export interface ProjectPlanAnchorSummary {
  planId: string;
  proposalEventId: string;
  title: string | null;
  confirmed: boolean;
  sourceAnchor: { assistantEventId: string; afterPartId: string };
  initiative?: {
    kind: "initiative" | "draft";
    initiativeId: string;
    title: string;
    versionId?: string;
    initiativePlanId: string;
    initiativePlanVersionId: string;
  };
}

export interface InitiativeReviewEntry {
  initiativeId: string;
  initiativePlanId: string;
  versionId: string;
  title: string;
  complete: boolean;
}

export interface InitiativePlanAnchorSummary {
  requestId: string;
  registered: boolean;
  reviewIdentity: string;
  initiativeId: string;
  versionId: string;
  title: string;
  fingerprint: string;
  sourceAnchor: { assistantEventId: string; afterPartId: string };
}

export interface ProjectPlanEntrySnapshot {
  epoch: string;
  sessionRevision: number;
  available: boolean;
  latestVersions: Record<string, number>;
  anchors: ProjectPlanAnchorSummary[];
  initiativeAnchors?: InitiativePlanAnchorSummary[];
  initiativeEntries?: InitiativeReviewEntry[];
  complete: boolean;
}

export interface ProjectPlanEntryFact {
  available: boolean;
  latestVersions?: Record<string, number>;
  anchors?: ProjectPlanAnchorSummary[];
  initiativeAnchors?: InitiativePlanAnchorSummary[];
  initiativeEntries?: InitiativeReviewEntry[];
  complete?: boolean;
  error?: unknown;
}

export interface DefinitionPlanRecord {
  sourceAnchor?: { assistantEventId: string; afterPartId: string } | null;
  planId: string;
  review?: import("../lib/definitionReview.ts").DefinitionReview;
  reviewReason?: string | null;
  currentSpecs?: { capability: string; content: string }[] | undefined;
  currentSpecsError?: unknown;
  currentContexts?: { context: string; content: string | null }[] | undefined;
  currentContextsError?: unknown;
  qualificationStale?: boolean;
  confirmationInitiative?: ProjectPlanAnchorSummary["initiative"];
  creationSequence: number;
  versionSequence?: number;
  latestProposalEventId: string | null;
  currentProposalEventId: string | null;
  fingerprint: string | null;
  submissionEventId: string | null;
  qualificationBasis?: string | null;
  terminal: boolean;
  abandoned: boolean;
  canAbandon?: boolean;
  versionConfirmed?: boolean;
  createdChange: DefinitionSaveResult["createdChange"];
  diagnostics?: unknown[];
}

export interface InitiativeCheckMemberResult {
  memberKey: string;
  basisFingerprint: string;
  status: "passed" | "conflict" | "notExecuted";
  reused: boolean;
  diagnostics?: unknown[];
}

export interface InitiativeCheckResult {
  checkId: string;
  initiativeId: string;
  versionId: string;
  targetCommit: string;
  destinationRef: string;
  workflow: string;
  fingerprint: string;
  status: "passed" | "conflict";
  members: InitiativeCheckMemberResult[];
  progress: { total: number; passed: number; conflict: number; notExecuted: number; reused: number };
  diagnostics?: unknown[];
}

export type InitiativeMemberRef =
  | { kind: "plan"; planId: string; versionId: string }
  | { kind: "change"; changeId: string; revision: number; definitionFingerprint?: string | null; frozenRevision?: number | null; frozenFingerprint?: string | null; definitionEditRevision: number };

export interface InitiativePlanMemberMaterial {
  member: InitiativeMemberRef;
  dependsOn: string[];
  title: string | null;
  description: string | null;
  changeStage: string | null;
}

export interface InitiativePlanVersionMaterial {
  versionId: string;
  sequence: number;
  title: string;
  description: string;
  fingerprint: string;
  members: InitiativePlanMemberMaterial[];
  check: InitiativeCheckResult | null;
  confirmed: boolean;
  canConfirm: boolean;
}

export interface InitiativePlanProposalMaterial {
  initiativeId: string;
  versions: InitiativePlanVersionMaterial[];
  target: { kind: "create" } | { kind: "revise"; initiativeId: string };
  destinationRef: string;
  baseCommit: string;
  confirmed: boolean;
}

export type InitiativeConfirmationStage = "prepareBaseline" | "createMembers" | "associate" | "completed";
export type InitiativeConfirmationMemberStatus = "pending" | "running" | "completed" | "failed" | "existing" | "skipped";

export interface InitiativeConfirmationMemberProgress {
  memberKey: string;
  kind: "plan" | "change";
  title: string | null;
  dependsOn: string[];
  status: InitiativeConfirmationMemberStatus;
  commandId: string | null;
  changeId: string | null;
  action: import("./action.ts").ActionExecution | null;
  error: unknown;
}

export interface InitiativeConfirmationProgress {
  commandId: string;
  initiativePlanId: string;
  versionId: string;
  title: string;
  stage: InitiativeConfirmationStage;
  completed: boolean;
  failed: boolean;
  completedNewPlans: number;
  totalNewPlans: number;
  initiative: InitiativeRecord | null;
  members: InitiativeConfirmationMemberProgress[];
}

export interface InitiativeVersionSummary {
  versionId: string;
  sequence: number;
  title: string;
  fingerprint: string;
  memberCount: number;
}

export interface InitiativeChangeMaterial {
  changeId: string;
  dependsOn: string[];
  title: string | null;
  description: string | null;
  stage: string | null;
  canCleanup?: boolean;
}

export interface EmptyInitiativeSummary {
  initiativeId: string;
  number: number;
  title: string;
}

export interface InitiativeRecord {
  initiativeId: string;
  title: string;
  description: string;
  status: "Active" | "Done" | "Abandoned";
  ready: boolean;
  canSetPrepared: boolean;
  source: { initiativePlanId: string; versionId: string; fingerprint: string };
  members: InitiativeChangeMaterial[];
  versions: InitiativeVersionSummary[];
  currentVersion: { versionId: string; initiativeId: string; sequence: number; title: string; description: string; fingerprint: string; members: { changeId: string; dependsOn: string[] }[]; draftVersionId: string; draftFingerprint: string } | null;
  mappings: { planId: string; planVersionId: string; changeId: string }[];
}

export interface InitiativePlanReading {
  review: import("../lib/definitionReview.ts").DefinitionReview;
  currentSpecs: NonNullable<DefinitionPlanRecord["currentSpecs"]>;
  currentSpecsError?: unknown;
  currentContexts: NonNullable<DefinitionPlanRecord["currentContexts"]>;
  currentContextsError?: unknown;
}

export interface InitiativePlanSessionMaterials {
  planReadings?: Record<string, InitiativePlanReading>;
  proposals: InitiativePlanProposalMaterial[];
  initiatives: InitiativeRecord[];
}

export interface DefinitionMaterialPage {
  definitionPlans?: DefinitionPlanRecord[];
  governanceEvents: SessionEvent[];
  governanceReadThroughSequence: number | null;
  definitionSaveCommands: DefinitionSaveCommand[];
  definitionSaveResults: DefinitionSaveResult[];
  initiativeMaterials?: InitiativePlanSessionMaterials;
}

export type DefinitionQualificationState = "eligible" | "initiative" | "unavailable" | "notApplicable";

export interface DefinitionQualification {
  proposalEventId: string;
  fingerprint: string | null;
  state: DefinitionQualificationState;
  reason: string | null;
  basis: string;
  diagnostics: unknown[];
  initiative?: ProjectPlanAnchorSummary["initiative"];
}

export type DefinitionConfirmationResponse =
  | { kind: "accepted"; save: DefinitionSaveResult }
  | { kind: "initiative"; planId: string; initiative: NonNullable<ProjectPlanAnchorSummary["initiative"]> }
  | { kind: "stateChanged"; planId: string; proposalEventId: string; reason: "modificationRequested" | "superseded" | "targetChanged" };

export interface AgentEventPage {
  definitionPlans?: DefinitionPlanRecord[];
  steeringBoundaries?: SteeringBoundary[];
  unverifiedInputPositionIds?: string[];
  matchedInputTurnIds?: string[];
  messages: SessionEvent[];
  partWindows?: AgentPartWindow[];
  contentRanges?: AgentContentRangeRef[];
  messageRevisions: Record<string, number>;
  contextPreparation?: AgentContextPreparation | null;
  internalRetry?: AgentInternalRetry | null;
  historySnapshotGeneration: number;
  hasMore: boolean;
  beforeCursor: string | null;
  history: AgentHistoryState;
  historyError?: import("./errors.ts").AppResponse | null;
  governanceEvents: SessionEvent[];
  governanceReadThroughSequence: number | null;
  definitionSaveCommands: DefinitionSaveCommand[];
  definitionSaveResults: DefinitionSaveResult[];
  initiativeMaterials?: InitiativePlanSessionMaterials;
}

export interface AgentTurnEventPage {
  sessionId: string;
  turnId: string;
  page: AgentEventPage;
}

export type AgentProbeState = "ready" | "detected" | "missing" | "error";

export interface AgentProbe {
  id: "codex" | "claude" | "deepseek" | "cursor" | "pi" | "opencode";
  name: string;
  runtimeContract: string;
  state: AgentProbeState;
  executablePath: string | null;
  version: string | null;
  account: string | null;
  accountSignedIn: boolean;
  accountAuthenticationChecked: boolean;
  accountAuthenticationDetail: string | null;
  apiKeyStored: boolean;
  authenticated: boolean;
  authMethod: "cli" | "apiKey" | null;
  chatCapable: boolean;
  customPath: boolean;
  detail: string | null;
}

export interface AgentConnectorStatus {
  adapter: string;
  state: "notRequired" | "missing" | "ready" | "error" | "updateAvailable" | "repairRequired" | "notInCatalog";
  version: string | null;
  detail: string | null;
  supportSource: string | null;
}

export interface ConnectorVerification {
  hostVersion: string;
  clientVersion: string;
  capabilities: string[];
  evidence: string;
}

export interface AgentConnectorCandidate {
  adapter: string;
  package: string;
  version: string;
  source: string;
  catalogSha256: string;
  integrity: string;
  upstreamVersion: string | null;
  verifiedAgainst: ConnectorVerification[] | null;
  selectedClient: { executablePath: string; version: string } | null;
}

export interface AgentConnectorUpdateState {
  adapter: string;
  state: "unchecked" | "checking" | "checked" | "failed" | "installing" | "verifying";
  checkedAt: number | null;
  candidate: {
    definition: { adapter: string; package: string; version: string; entry: string; integrity: string; releaseNotes: string; upstreamVersion: string | null; verifiedAgainst: ConnectorVerification[] | null };
    directory: { package: string; version: string; integrity: string; archiveUrl: string; catalogSha256: string };
    basis: { nodeDigest: string; selectedClient: { executablePath: string; version: string } | null };
    confirmationToken: string;
  } | null;
  detail: string | null;
  diagnostic: import("./errors.ts").AppResponse | null;
}

export type AgentConnectionState = "connected" | "connecting" | "disconnected" | "failed";

export interface ImageInputEligibility {
  accepted: boolean;
  reason: string | null;
}

export interface AgentModelOption {
  providerId?: string | null;
  id: string;
  name: string;
  description: string | null;
  isDefault: boolean;
  inputModalities: string[];
  imageInput: ImageInputEligibility;
  defaultReasoningEffort: string | null;
  supportedReasoningEfforts: string[];
  defaultServiceTier: string | null;
  supportedServiceTiers: string[];
}

export interface AgentRuntimeFingerprint {
  agent: string;
  runtime: string;
}

export interface AgentLaunchSettings {
  disabled: boolean;
  program: string | null;
  args: string[];
  env: Record<string, string>;
  restrictEnvironment: boolean;
  profiles: Record<string, string>;
  selectedProfile: string | null;
}

export interface AgentConfiguration {
  launchSettings?: Record<string, AgentLaunchSettings>;
  revision: string | null;
  customAgents: CustomAgentDefinition[];
  runtimeSelections: Record<string, string>;
  authenticationSelections: Record<string, string>;
}

export interface CustomAgentDefinition {
  id: string;
  name: string;
  program: string;
  args: string[];
  env: Record<string, string>;
}

export type AgentIntegrationMode = "conversational" | "configurationOnly";
export interface AgentIntegrationDefinition {
  adapter: string;
  name: string;
  mode: AgentIntegrationMode;
  runtimeOptions: Array<{ id: string; label: string; runtimeContract: string }>;
  authenticationOptions: Array<{
    id: string;
    label: string;
    credentialKind: "account" | "apiKey" | "providerCredentials";
    interaction: "login" | "secretEditor" | "providerConfiguration";
  }>;
  connectionProtocol: null | { kind: "acp" | "officialSdk"; delivery: "managed" | "native" };
  steering: "nativeBoundary" | "unverified";
  modelDiscovery?: "startup" | "onDemand";
  refreshAfterLoginFailure?: boolean;
}

export interface AgentAuthenticationOptionStatus {
  authenticationId: string;
  state: "unchecked" | "ready" | "missing" | "error";
  account: string | null;
  detail: string | null;
}

export interface AgentMetadataEntry {
  adapter: string;
  runtimeFingerprint: AgentRuntimeFingerprint;
  probe: AgentProbe;
  models: AgentModelOption[];
  executablePath: string;
  version: string;
  versionMajor: number | null;
  validatedAtMs: number;
}

export type AgentModelDiscovery = { state: "pending" | "loading" | "ready" | "authenticationRequired" | "failed"; detail: string | null; diagnostic?: import("./errors.ts").AppResponse | null };

export type AgentInitializationState = "unconfigured" | "initializing" | "ready" | "authenticationRequired" | "failed";

export interface AgentConnectionCapabilities {
  instanceId: string;
  sessionId: string;
  capabilities: {
    facts: Record<string, { status: "supported" | "unsupported" | "unknown" | "failed"; reason: string | null; source: string }>;
    actualDeclaration: unknown;
    agentVersion: string | null;
    targetDeclaration: unknown;
    targetConnectorVersion: string | null;
    deliveryDifferences: string[];
  };
}

export interface AgentMetadataCache {
  configurationRevision: string;
  initializationStates?: Record<string, AgentInitializationState>;
  permissionModes?: Record<string, AgentPermissionMode[]>;
  modelDiscovery?: Record<string, AgentModelDiscovery>;
  modelDiscoveryDiagnostics?: Record<string, import("./errors.ts").AppResponse>;
  entries: Record<string, AgentMetadataEntry>;
  definitions: AgentIntegrationDefinition[];
  conversationAvailable?: Record<string, boolean>;
  durableCorrection?: Record<string, boolean>;
  connectionStates?: Record<string, AgentConnectionState>;
  initializedCapabilities?: Record<string, AgentConnectionCapabilities["capabilities"]>;
  connectionCapabilities?: Record<string, AgentConnectionCapabilities[]>;
  connectionDetails?: Record<string, string | null>;
  connectionLayers?: AgentConnectionLayers[];
  unlistedConnectors?: AgentConnectorStatus[];
  customAgents?: CustomAgentDefinition[];
}

export interface AgentConnectionLayer {
  state: string;
  detail: string | null;
  diagnostic?: import("./errors.ts").AppResponse | null;
  version: string | null;
}

export interface AgentAdvertisedAuthMethod {
  id: string;
  name: string;
  kind: string | null;
  requiresTerminal: boolean;
}

export interface AgentAuthenticationLayer {
  diagnostic?: import("./errors.ts").AppResponse | null;
  options?: AgentAuthenticationOptionStatus[];
  state: string;
  detail: string | null;
  methods: AgentAdvertisedAuthMethod[];
}

export interface AgentNodeLayer {
  state: string;
  version: string | null;
  detail: string | null;
}

export interface AgentRuntimeOptionAvailability {
  id: string;
  label: string;
  available: boolean;
  checked?: boolean;
  version: string | null;
  detail: string | null;
  diagnostic?: import("./errors.ts").AppResponse | null;
}

export interface AgentAvailabilityLayer {
  repair: "application" | "loginShell" | "configuredProgram" | "selection" | null;
  state: string;
  detail: string | null;
  options: AgentRuntimeOptionAvailability[];
  checking?: boolean;
  checkingOptions?: string[];
}

export interface AgentConnectionMaintenance {
  action: "update" | "refreshUpdate" | null;
  detail: string | null;
}

export interface AgentConnectionLayers {
  launchSource?: { program: string; modelsOnDemand: boolean } | null;
  checks: import("./checks.ts").CheckItem[];
  runtimeSelection: string;
  authenticationSelection: string;
  connectorUpdate?: AgentConnectorUpdateState | null;
  configurationLocked?: boolean;
  adapter: string;
  node: AgentNodeLayer;
  availability: AgentAvailabilityLayer;
  install: AgentConnectionLayer;
  authentication: AgentAuthenticationLayer;
  connection: AgentConnectionLayer;
  connectionWarning?: {
    stage: "runtime" | "authentication" | "component" | "protocol";
    detail: string;
    diagnostic: NonNullable<AgentConnectionLayer["diagnostic"]>;
  } | null;
  capability: AgentConnectionLayer;
  nextAction: "none" | "checking" | "node" | "download" | "runtime" | "install" | "repair" | "authenticate" | "connect";
  maintenance: AgentConnectionMaintenance;
}

export interface AgentTurnResult {
  turn: AgentTurn;
  session: AgentSession;
  transcript: AgentEventPage;
  eventCount: number;
}

export type AgentTurnStatus = "starting" | "running" | "cancelling" | "completed" | "failed" | "interrupted";
export type AgentTurnPhase = "accepted" | "dispatching" | "dispatched" | "streaming" | "settling" | "terminal";
export type AgentTurnOutcome = "completed" | "failed" | "interrupted" | "unknown";

export interface AgentTurn {
  id: string;
  sessionId: string;
  model: string | null;
  reasoningEffort: string | null;
  serviceTier: string | null;
  actionExecutionId: string | null;
  permissionMode: AgentPermissionMode | null;
  inputFingerprint: string | null;
  confirmedDefinitionEventId?: string | null;
  definitionConfirmationBasis?: { changeRevision: number; workspaceHead: string } | null;
  eventId: string;
  status: AgentTurnStatus;
  phase: AgentTurnPhase;
  outcome: AgentTurnOutcome | null;
  providerTurnId: string | null;
  providerSessionId?: string | null;
  providerTurns?: SessionProviderTurn[];
  startedAtMs: number;
  finishedAtMs: number | null;
  error: string | null;
  revision: number;
}

export interface AgentMessageUpdate {
  providerDurationMs?: number | null;
  providerTurns?: SessionProviderTurn[];
  streamSessionId: string;
  sessionId: string;
  eventId: string;
  historySnapshotGeneration: number;
  revision: number;
  sequence: number;
  partCount: number;
  parts: Array<{ index: number; part: SessionMessagePart; appendText: boolean }>;
  contentRanges?: AgentContentRangeRef[];
  contextPreparation?: "contextCompaction" | null;
  internalRetry?: AgentInternalRetryObservation | null;
}

export interface AgentTurnStarted {
  streamSessionId: string;
  sessionId: string;
  startedAtMs: number;
}

export interface AgentTurnStartedPayload extends AgentTurnStarted {
  session: AgentSession;
}

export interface AgentTurnFinished {
  streamSessionId: string;
  sessionId: string;
}

export interface AgentSessionEstablished {
  streamSessionId: string;
  session: AgentSession;
  page: AgentEventPage;
  eventCount: number;
}
