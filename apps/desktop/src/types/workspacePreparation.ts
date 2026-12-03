export type WorkspacePreparationRun = {
  projectId: string;
  attemptId: string;
  workspace: string;
  command: string;
  nodeBasis: string;
  status: "running" | "succeeded" | "failed" | "skipped";
  startedAtMs: number;
  finishedAtMs: number | null;
  exitCode: number | null;
  output: string;
  outputTruncated: boolean;
  error: string | null;
  diagnostic?: import("./errors.ts").AppResponse | null;
  runCount: number;
};
export type WorkspacePreparationSettings = { command: string };
