import type { RunSummary, CaseReceipt, ResultStatus, RunOutcome } from "../runner/types.ts";

export type ReportRun = RunSummary;
export type AtomicReportRun = ReportRun & { caseResults: CaseReceipt[] };
export interface ReportEvent {
  schemaVersion: 1; sequence: number; runId: string; type: string; time: string;
  definitionId?: string; stepIndex?: number; status?: ResultStatus; exitCode?: number | null;
  command?: string; outcome?: RunOutcome; total?: number; completed?: number;
  caseId?: string; attempt?: number; granularity?: "case" | "step";
  [field: string]: unknown;
}
export type AllureStatus = "passed" | "failed" | "broken" | "skipped";
export interface ReportAttachment { name: string; source: string; type: string }
export interface AllureStep {
  name: string; status: AllureStatus; stage: string;
  start?: number | undefined; stop?: number | undefined;
  statusDetails: { message?: string | undefined }; attachments: ReportAttachment[];
}
export interface AllureResult {
  uuid: string; historyId: string; testCaseId: string; fullName: string; name: string;
  description: string; status: AllureStatus; stage: string;
  start?: number | undefined; stop?: number | undefined;
  statusDetails: { message?: string | undefined };
  labels: { name: string; value: string }[];
  parameters?: { name: string; value: string; excluded?: boolean }[];
  steps?: AllureStep[];
  attachments: ReportAttachment[];
}
export type AttachmentPublisher = (name: string, input: string, type?: string, original?: string) => ReportAttachment | null;
