import type { CheckItem } from "./checks.ts";
export interface SemanticDocument {
  path: string;
  key: string;
  title: string;
  fingerprint: string;
  requirements: SemanticRequirement[];
}

export interface SemanticRequirement {
  title: string;
  content: string;
  scenarios: SemanticScenario[];
}

export interface SemanticScenario {
  title: string;
  content: string;
}

export interface OpenSpecDocumentRead {
  value: SemanticDocument | null;
  loading: boolean;
  error: unknown;
}

export interface OpenSpecSpecEntry {
  path: string;
  key: string;
  title: string;
}

export interface OpenSpecSpecDirectory {
  specsRoot: string;
  entries: OpenSpecSpecEntry[];
}

export interface PrincipleRecord {
  key: string;
  legacyKey?: string;
  title: string;
  content: string;
  scope: { kind: "global" } | { kind: "project"; projectId: string };
  application: "base" | "optional";
  revision: number;
}

export interface NodeRuntimeStatus {
  available: boolean;
  supported: boolean;
  command: string | null;
  version: string | null;
  minimumVersion: string;
  source: string | null;
  npm: { command: string; version: string } | null;
}

export interface OpenSpecRuntimeStatus {
  checks: CheckItem[];
  node: NodeRuntimeStatus;
  executionBasis: { command: string; version: string; digest: string } | null;
  nodeCandidates: NodeRuntimeStatus[];
  nodeSelection: "automatic" | "selected";
  cliAvailable: boolean;
  cliPath: string | null;
  cliVersion: string | null;
}

export interface OpenSpecInitResult {
  initialized: boolean;
  alreadyPresent: boolean;
  cliVersion: string | null;
  files: string[];
}

export type ProjectGovernanceMode = "pure" | "sdable" | "external";

export interface ProjectGovernanceSelection {
  schema: string;
  mode: ProjectGovernanceMode;
  warnings?: { level: string; path: string; message: string }[];
}

export interface OpenSpecUninstallResult {
  removedFiles: string[];
  openSpecRootRemaining: boolean;
}
