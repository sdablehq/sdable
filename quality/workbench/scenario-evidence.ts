import { readFileSync } from "node:fs";
import path from "node:path";
import { createHash } from "node:crypto";
import { firstReleaseDefinition } from "../deferred/service-preview.ts";
import { digest } from "../spec-scenarios.ts";
import { inspectAtomicEvidence } from "../reporters/allure-atomic.ts";
import { readReportEvents } from "../reporters/allure-results.ts";
import { workspaceSourceDigest, currentArtifactIssues } from "../runner/material.ts";

import type { BinaryLike } from "node:crypto";
import type { Catalog } from "../catalog/types.ts";
import type { MaterialArtifacts, ResultStatus } from "../runner/types.ts";
import type { AtomicReportRun, ReportRun } from "../reporters/types.ts";
import type { RunRead, ScenarioEvidence, ScenarioEvidenceRow } from "./types.ts";
import type { projectScenarios } from "../scenarios/catalog.ts";
type EvidenceRun = ReportRun & { evidenceIssues?: string[]; materialIssues?: string[] };

const sha = (value: BinaryLike) => createHash("sha256").update(value).digest("hex");
const priorities: ResultStatus[] = ["failed", "timed-out", "cancelled", "incomplete", "environment-unavailable", "unimplemented", "skipped", "passed"];

export function attachScenarioEvidence(projection: ReturnType<typeof projectScenarios>, catalog: Catalog, summaries: EvidenceRun[], currentSourceDigest: string | null, sourceDigests = new Map<string, string>()) {
  const definitions = new Map(catalog.definitions.map(item => [item.id, item]));
  const currentDigests = new Map<string, string>();
  function currentDigest(id: string) {
    const definition = definitions.get(id);
    if (!definition) return undefined;
    if (!currentDigests.has(id)) currentDigests.set(id, digest(firstReleaseDefinition(definition)));
    return currentDigests.get(id);
  }
  const rows: ScenarioEvidenceRow[] = projection.rows.map(row => {
    const candidates = summaries.filter(run => run.scope?.scenarios?.some(item => item.id === row.id));
    let historical: ScenarioEvidence | null = null;
    for (const run of candidates) {
      const basis = run.scope!.scenarios.find(item => item.id === row.id)!;
      const results = (Array.isArray(run.results) ? run.results : []).filter(result => basis.definitionIds.includes(result.definitionId));
      const frozen = new Map((Array.isArray(run.definitions) ? run.definitions : []).map(item => [item.id, item]));
      const currentBindings = row.definitionIds;
      const sameDefinitions = currentBindings.length > 0 && currentBindings.length === basis.definitionIds.length && currentBindings.every(id => basis.definitionIds.includes(id) && frozen.has(id) && currentDigest(id) === digest(frozen.get(id)));
      const materialKnown = !!currentSourceDigest && sourceDigests.has(run.runId);
      const sameSource = materialKnown && sourceDigests.get(run.runId) === currentSourceDigest;
      const matchingBasis = row.changeStatus === "unchanged" && row.current && basis.digest === digest(row.current) && sameDefinitions;
      const current = matchingBasis && sameSource;
      const missingResults = currentBindings.some(id => !results.some(result => result.definitionId === id));
      const status = run.outcome === "cancelled" ? "cancelled" : (run.evidenceIssues?.length || run.materialIssues?.length) ? "incomplete" : run.state !== "finished" || run.outcome === "running" || missingResults
        ? "incomplete" : priorities.find(value => results.some(item => item.status === value)) ?? "unverified";
      const evidence: ScenarioEvidence = { status: matchingBasis && !materialKnown ? "incomplete" : current ? status : "stale", runId: run.runId, startedAt: run.startedAt, granularity: "definition", outcome: run.outcome,
        reason: run.materialIssues?.length ? run.materialIssues.join("；") : run.evidenceIssues?.length ? `运行证据不完整：${run.evidenceIssues[0]}` : !materialKnown ? "执行材料缺失或无法核对，不能确认当前验证结果" : current ? "结果来自该 Run 的用例组；关联不等于逐个场景的原子证明" : "场景、测试定义或源码材料已变化；保留历史结果供查看" };
      if (current || matchingBasis && !materialKnown) return { ...row, evidence };
      historical ??= evidence;
    }
    return { ...row, evidence: historical ?? { status: "unverified", granularity: "definition", reason: "没有可用于当前基础的执行记录" } };
  });
  const evidenceCounts = (group: ScenarioEvidenceRow[]) => ({ failed: group.filter(row => ["failed", "timed-out"].includes(row.evidence.status)).length,
    staleEvidence: group.filter(row => row.evidence.status === "stale").length });
  return { rows, summary: { ...projection.summary, ...evidenceCounts(rows),
    specs: Object.fromEntries(Object.entries(projection.summary.specs).map(([key, value]) => [key, { ...value, ...evidenceCounts(rows.filter(row => row.capability === key)) }])),
    requirements: Object.fromEntries(Object.entries(projection.summary.requirements).map(([key, value]) => [key, { ...value, ...evidenceCounts(rows.filter(row => `${row.capability}\u0000${row.requirement}` === key)) }])) } };
}

export function readScenarioEvidence(root: string, projection: ReturnType<typeof projectScenarios>, catalog: Catalog, runIds: string[], readRun: (root: string, runId: string) => Pick<RunRead, 'summary'>) {
  const summaries: EvidenceRun[] = [];
  const sourceDigests = new Map<string, string>();
  const artifactCache = new Map<string, string>();
  let sourceDigest: string | null = null;
  try { sourceDigest = workspaceSourceDigest(root); } catch {  }
  for (const id of runIds) {
    try {
      const run: EvidenceRun = readRun(root, id).summary;
      const limitations: string[] = [];
      const events = readReportEvents(path.join(root, ".test-results", "runs", id), id, limitations, run.schemaVersion);
      try {
        run.evidenceIssues = Array.isArray(run.caseResults) ? inspectAtomicEvidence(run as AtomicReportRun, events, limitations).issues : ["缺少原子执行记录"];
      } catch { run.evidenceIssues = ["运行记录结构不完整"]; }
      summaries.push(run);
      const manifest = JSON.parse(readFileSync(path.join(root, ".test-results", "runs", id, "material/manifest.json"), "utf8")) as { files: { path: string; digest: string }[]; artifacts?: MaterialArtifacts; digest: string };
      const runSourceDigest = sha(JSON.stringify(manifest.files));
      sourceDigests.set(id, runSourceDigest);
      if (run.scope?.scenarios?.length && runSourceDigest === sourceDigest) {
        const artifacts = manifest.artifacts ?? {};
        const materialDigest = sha(JSON.stringify({ manifest: manifest.files, runtime: artifacts.runtime ?? [], targetBundles: artifacts.targetBundles ?? [], tools: artifacts.tools ?? [], dependencies: artifacts.dependencies ?? null, environmentBindings: artifacts.environmentBindings ?? [] }));
        run.materialIssues = materialDigest !== manifest.digest || manifest.digest !== run.artifactDigest
          ? ["冻结材料摘要与 Run 不一致"] : currentArtifactIssues(root, artifacts, artifactCache);
        if (run.platform !== `${process.platform}-${process.arch}`) run.materialIssues.push("当前平台与 Run 不同");
      }
    } catch {  }
  }
  return attachScenarioEvidence(projection, catalog, summaries, sourceDigest, sourceDigests);
}
