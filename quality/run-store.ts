import { appendFileSync, mkdirSync } from "node:fs";
import { publishBytes, appendBytes } from "@sdable/node-operations/publication";
import path from "node:path";
import { randomUUID } from "node:crypto";

import type { TestDefinition } from "./catalog/types.ts";
import type { RunSummary, RunOutcome, VerificationBasis, RunEvent } from "./runner/types.ts";
import { failureProperty } from "./contracts/value.ts";

export function createRunStore({ planId, revision, verificationBasis, definitions = [], workingTreeDirty = false, artifactDigest = null, root = process.cwd() }: {
  planId: string; revision: string; verificationBasis: VerificationBasis; definitions?: TestDefinition[];
  workingTreeDirty?: boolean; artifactDigest?: string | null; root?: string;
}) {
  const startedAt = new Date();
  const runId = `${startedAt.toISOString().replace(/[:.]/g, "-")}-${randomUUID().slice(0, 8)}`;
  const directory = path.join(root, ".test-results", "runs", runId);
  mkdirSync(path.dirname(directory), { recursive: true });
  mkdirSync(directory);
  mkdirSync(path.join(directory, "stdout"));
  mkdirSync(path.join(directory, "stderr"), { recursive: true });

  let sequence = 0;
  const limitations: string[] = [];
  const summary: RunSummary = {
    schemaVersion: 1,
    runId,
    planId,
    revision,
    workingTreeDirty,
    artifactDigest,
    verificationBasis,
    platform: `${process.platform}-${process.arch}`,
    startedAt: startedAt.toISOString(),
    endedAt: null,
    outcome: "running",
    completed: 0,
    total: 0,
    limitations,
    results: [],
    definitions: structuredClone(definitions),
  };

  publishBytes(path.join(directory, "events.jsonl"), "", { mode: "createNew" });
  let summaryPublished = false;
  let fenced = false;
  const publish = <T>(body: () => T): T => {
    if (fenced) throw new Error("Run publication is uncertain; retain its files for diagnostics");
    try { return body(); }
    catch (error) { if (failureProperty(error, 'commitUncertain')) fenced = true; throw error; }
  };
  const persistSummary = () => publish(() => {
    publishBytes(path.join(directory, "summary.json"), `${JSON.stringify(summary, null, 2)}\n`,
      { mode: summaryPublished ? "replace" : "createNew" });
    summaryPublished = true;
  });

  const event = (type: string, data: Record<string, unknown> = {}): RunEvent => {
    const record: RunEvent = {
      schemaVersion: 1,
      sequence: sequence + 1,
      runId,
      type,
      time: new Date().toISOString(),
      ...data,
    };
    publish(() => appendBytes(path.join(directory, "events.jsonl"), `${JSON.stringify(record)}\n`));
    sequence = record.sequence;
    return record;
  };

  const appendOutput = (stream: "stdout" | "stderr", definitionId: string, stepIndex: number, chunk: string | Uint8Array) => {
    const outputFile = path.join(directory, stream, `${definitionId}-${String(stepIndex + 1).padStart(2, "0")}.log`);
    appendFileSync(outputFile, chunk);
  };

  const limitation = (message: string) => {
    if (limitations.includes(message)) return;
    limitations.push(message);
    event("run.limitation", { message });
    persistSummary();
  };

  const finish = (outcome: Exclude<RunOutcome, "running">) => {
    event("run.finished", { outcome, completed: summary.completed, total: summary.total });
    summary.outcome = outcome;
    summary.endedAt = new Date().toISOString();
    persistSummary();
  };

  persistSummary();
  return { directory, event, appendOutput, limitation, finish, persistSummary, runId, summary };
}
