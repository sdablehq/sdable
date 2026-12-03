import type { ExecutionCapability, TestDefinition, TestScope, TestStep } from "../catalog/types.ts";

export type StepDefinition = Pick<TestDefinition, "id" | "parameters" | "timeoutMs"> & {
  resources?: Partial<TestDefinition["resources"]>;
  materialInputs?: TestDefinition["materialInputs"];
  capabilities?: ExecutionCapability[];
};
export type MaterialStep = Pick<TestStep, "args"> & Partial<Pick<TestStep, "command" | "adapter">>;
export interface MaterialDefinition {
  conditions?: Partial<TestDefinition["conditions"]>;
  materialInputs?: TestDefinition["materialInputs"];
  steps: MaterialStep[];
}

export type ResultStatus = "passed" | "failed" | "skipped" | "timed-out" | "cancelled" | "environment-unavailable" | "incomplete" | "unimplemented";
export type RunOutcome = "running" | "passed" | "failed" | "cancelled";
export interface ResourceBudget { workers: number; cpu: number; memoryMb: number; providerSlots: number; providerCalls: number }
export interface ExecutionOptions {
  capabilities: ExecutionCapability[];
  repeat: number;
  failurePolicy: "continue" | "stop";
  budget: ResourceBudget & { timeoutMs: number };
}
export interface RunPreview {
  selection: string;
  scope: ResolvedScope;
  definitions: (Pick<TestDefinition, "id" | "title" | "capabilities"> & { available: boolean; reason: string | null })[];
  options: ExecutionOptions;
  diagnostics: { scenarioId?: string; definitionId?: string; message: string }[];
  canStart: boolean;
}
export interface VerificationBasis { specSetDigest: string; coverageDigest: string; catalogDigest: string; planDigest: string }
export interface ResolvedScope { definitionIds: string[]; scenarioIds: string[]; missingScenarioIds: string[]; staleScenarioIds: string[] }
export interface ScenarioSnapshot { id: string; capability: string; requirement: string; scenario: string; digest: string; definitionIds: string[] }
export interface ScopeSnapshot extends ResolvedScope { selector: TestScope; scenarios: ScenarioSnapshot[] }
export interface FrozenArtifact { path: string; digest: string; fileCount: number; kind: "cow-snapshot" | "file-copy" }
export type EnvironmentBinding =
  | { name: string; kind: "missing" | "present" | "invalid-path" }
  | { name: string; kind: "file"; path: string; digest: string }
  | { name: string; kind: "frozen-file"; path: string; frozenRelative: string; digest: string };
export interface MaterialArtifacts {
  runtime?: FrozenArtifact[];
  targetBundles?: FrozenArtifact[];
  tools?: { path: string; digest: string; sizeBytes: number }[];
  dependencies?: FrozenArtifact & { nodeVersion: string };
  environmentBindings?: EnvironmentBinding[];
}
export interface FrozenMaterial {
  directory: string;
  digest: string;
  revision: string;
  fileCount: number;
  artifacts: MaterialArtifacts;
  dependencyRoot: string | null;
}
export interface NativeResourceGroup { role: "node" | "cua" | "driver"; supervisorPid: number; supervisorStartedAt: string }
export interface NativeResourceReceipt { schemaVersion: 1; groups: NativeResourceGroup[]; runtimeRoot?: string; instanceKey?: string; resourceContext?: import('@sdable/service-runtime/resource-types').ResourceContext }
export interface NativeCleanupResult {
  present: boolean; complete: boolean; errors: string[];
  registeredRoles?: string[];
  identityComplete?: boolean;
}
export interface FrameworkCase {
  id: string; title: string; status: ResultStatus; durationMs: number; attempt: number;
  kind?: "case";
  source?: string | undefined;
  expectedSkipped?: boolean | undefined;
  skipReason?: string | undefined;
  message?: string | undefined;
  granularity?: "case" | "step" | undefined;
}
export interface ParsedCases { cases: FrameworkCase[]; complete: boolean; success?: boolean; message?: string | undefined }
export interface StepResult {
  status: ResultStatus; cases: FrameworkCase[]; durationMs: number;
  message?: string | undefined; buildMs?: number; cleanupMs?: number;
  cleanup?: NativeCleanupResult; exitCode?: number | null;
}
export type RecordedFramework = "node-test" | "vitest" | "cargo-test" | "playwright" | "process";
export type RecordedStep = Omit<TestStep, "adapter"> & { adapter: RecordedFramework };
export type RecordedDefinition = Omit<TestDefinition, "steps" | "materialInputs"> & { steps: RecordedStep[]; materialInputs?: string[] };
export interface CaseReceipt {
  caseId: string; definitionId: string; definitionIds: string[]; stepIndex: number;
  title: string; status: ResultStatus; durationMs: number; framework: RecordedFramework;
  source?: string | undefined; message?: string | undefined; expectedSkipped?: boolean;
  skipReason?: string | undefined; attempt: number; granularity: "case" | "step";
}
export interface DefinitionResult {
  definitionId: string; status: ResultStatus; durationMs: number;
  reason?: string | undefined; caseCounts?: Partial<Record<ResultStatus, number>>;
}
export interface RunTimings { buildMs: number; prepareMs: number; queueMs: number; executeMs: number; cleanupMs: number; reportMs: number }
export interface RunSummary {
  schemaVersion: 1; runId: string; planId: string; revision: string;
  workingTreeDirty: boolean; artifactDigest: string | null; verificationBasis: VerificationBasis;
  platform: string; startedAt: string; endedAt: string | null; outcome: RunOutcome;
  completed: number; total: number; limitations: string[];
  definitions: RecordedDefinition[]; results: DefinitionResult[];
  state?: "queued" | "preparing" | "running" | "finished";
  coordinatorPid?: number; budget?: ResourceBudget; scope?: ScopeSnapshot;
  executionOptions?: ExecutionOptions; caseResults?: CaseReceipt[]; timings?: RunTimings;
  material?: FrozenMaterial | null;
}
export interface RunEvent {
  schemaVersion: 1; sequence: number; runId: string; type: string; time: string;
  [field: string]: unknown;
}
export interface RunStore {
  directory: string; runId: string; summary: RunSummary;
  event(type: string, data?: Record<string, unknown>): RunEvent;
  appendOutput(stream: "stdout" | "stderr", definitionId: string, stepIndex: number, chunk: string | Uint8Array): void;
  limitation(message: string): void;
  persistSummary(): void;
  finish(outcome: Exclude<RunOutcome, "running">): void;
}
export interface StepContext {
  store: { event(type: string, data?: Record<string, unknown>): unknown; appendOutput: RunStore["appendOutput"] };
  material: Pick<FrozenMaterial, "directory"> & Partial<FrozenMaterial>;
  directory: string; root: string; stepIndex: number; workers: number;
  signal?: AbortSignal | undefined; executionId?: string | undefined;
  failurePolicy?: ExecutionOptions["failurePolicy"] | undefined;
}
