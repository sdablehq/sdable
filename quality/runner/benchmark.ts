import { pathToFileURL } from "node:url";
import { startRun } from "./execution.ts";
import { coverageForDefinitions } from "../coverage-report.ts";

import type { CoverageBinding, TestDefinition } from '../catalog/types.ts';
import type { RunSummary, CaseReceipt, FrozenMaterial, DefinitionResult } from './types.ts';

export type BenchmarkRun = Pick<RunSummary, "runId" | "planId" | "startedAt" | "endedAt" | "outcome" | "timings"> & {
  material?: Pick<FrozenMaterial, "digest"> | null;
  definitions: Pick<TestDefinition, "id" | "coverage">[];
  results: Pick<DefinitionResult, "definitionId" | "status">[];
  caseResults?: (Pick<CaseReceipt, "caseId" | "attempt" | "status" | "granularity"> & ({ definitionIds: string[]; definitionId?: string } | { definitionIds?: undefined; definitionId: string }))[];
};

const canonical = (value: unknown) => JSON.stringify(value);
const sorted = <T>(values: readonly T[]) => [...values].sort((a, b) => canonical(a).localeCompare(canonical(b)));
const coverage = (values: readonly CoverageBinding[]) => sorted((values ?? []).map(value => Object.fromEntries(Object.entries(value).sort(([a], [b]) => a.localeCompare(b)))));
const wall = (summary: BenchmarkRun) => {
  const started = Date.parse(summary.startedAt);
  const ended = Date.parse(summary.endedAt ?? '');
  return Number.isFinite(started) && Number.isFinite(ended) && ended >= started ? ended - started : null;
};
function atomicFacts(summary: BenchmarkRun) {
  return sorted((summary.caseResults ?? []).map(row => ({
    caseId: row.caseId, attempt: row.attempt, status: row.status,
    granularity: row.granularity, definitionIds: [...(row.definitionIds ?? [row.definitionId!])].sort(),
    coverage: coverage(coverageForDefinitions(summary.definitions ?? [], row.definitionIds ?? [row.definitionId!])),
  })));
}
function definitionFacts(summary: BenchmarkRun) {
  return sorted((summary.results ?? []).map(row => ({ definitionId: row.definitionId, status: row.status })));
}

export function compareRunFacts(serial: BenchmarkRun, parallel: BenchmarkRun) {
  const differences = [];
  if (!serial.material?.digest || serial.material.digest !== parallel.material?.digest) differences.push("material digest differs or is missing");
  if (serial.planId !== parallel.planId) differences.push("Test Plan differs");
  if (serial.outcome !== parallel.outcome) differences.push("Run outcome differs");
  if (canonical(definitionFacts(serial)) !== canonical(definitionFacts(parallel))) differences.push("Definition outcomes differ");
  const serialCases = atomicFacts(serial);
  const parallelCases = atomicFacts(parallel);
  if (serialCases.length !== new Set(serialCases.map(item => item.caseId)).size || parallelCases.length !== new Set(parallelCases.map(item => item.caseId)).size) differences.push("duplicate atomic identity");
  if (canonical(serialCases) !== canonical(parallelCases)) differences.push("atomic identity, attempt, status, or coverage differs");
  if (wall(serial) === null || wall(parallel) === null) differences.push("wall timing is missing");
  return {
    comparable: differences.length === 0,
    differences,
    runs: { serial: serial.runId, parallel: parallel.runId },
    materialDigest: serial.material?.digest ?? null,
    wallMs: { serial: wall(serial), parallel: wall(parallel) },
    phaseMs: { serial: serial.timings ?? null, parallel: parallel.timings ?? null },
    definitionCount: definitionFacts(serial).length,
    atomicCount: serialCases.length,
  };
}

export async function compareScheduling({ root = process.cwd(), selection = "fast", definitionIds, parallelWorkers = 2, helperPath }: { root?: string; selection?: string; definitionIds?: string[]; parallelWorkers?: number; helperPath?: string } = {}) {
  if (!Number.isInteger(parallelWorkers) || parallelWorkers < 2 || parallelWorkers > 64) throw new Error("parallelWorkers must be an integer from 2 to 64");
  const serial = await startRun({ root, selection, definitionIds, workers: 1, report: false, helperPath });
  const serialSummary = await serial.completion;
  const parallel = await startRun({ root, selection, definitionIds, workers: parallelWorkers, report: false, helperPath });
  const parallelSummary = await parallel.completion;
  return { ...compareRunFacts(serialSummary, parallelSummary), workers: { serial: 1, parallel: parallelWorkers } };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const selection = process.argv[2] ?? "fast";
  const parallelWorkers = Number(process.argv[3] ?? 2);
  const result = await compareScheduling({ selection, parallelWorkers });
  process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
  if (!result.comparable) process.exitCode = 1;
}
