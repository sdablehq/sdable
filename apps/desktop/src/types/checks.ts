export interface CheckFailure { code: number; data: unknown; message: string }
export type CheckDetail =
  | { kind: "comparison"; label: string; expected: string; actual: string }
  | { kind: "paths"; label: string; paths: string[] };
export interface CheckReason { code: string; message: string; details: CheckDetail[] }
export type CheckConclusion =
  | { kind: "passed" }
  | { kind: "blocked"; reason: CheckReason }
  | { kind: "failed"; error: CheckFailure }
  | { kind: "notApplicable"; reason: CheckReason };
export type CheckState =
  | { status: "notRun"; reason: CheckReason; dependencies: string[] }
  | { status: "running" }
  | { status: "settled"; conclusion: CheckConclusion };
export interface CheckItem { id: string; title: string; state: CheckState }
