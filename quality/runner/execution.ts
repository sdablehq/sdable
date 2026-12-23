import { existsSync, readdirSync, readFileSync, realpathSync, rmSync } from "node:fs";
import path from "node:path";
import { createHash, randomUUID } from "node:crypto";
import { loadCatalog } from "../catalog/repository.ts";
import { createRunStore } from "../run-store.ts";
import { errorDiagnostics } from "@sdable/node-operations/error-diagnostics";
import { withWriterLease } from "@sdable/node-operations/writer-lease";
import { buildWriterLock } from "../../tooling/build/src/writer-lock-helper.ts";
import { publishBytes, appendBytes } from "@sdable/node-operations/publication";
import { generateAllureReport } from "../reporters/allure-report.ts";
import { freezeMaterial, gitBasis, workspaceSourceDigest } from "./material.ts";
import { executeStep } from "./step.ts";
import { inspectRunSelection } from "./selection.ts";
import { applyExecutionIntensity, definitionAvailability } from "./options.ts";
import { materialInputEnvironment, openSpecRuntimeOwner, prepareMaterialInputs } from "../material-inputs/index.ts";
import type { BinaryLike } from "node:crypto";
import type { TestDefinition, TestStep } from "../catalog/types.ts";
import type { RunSelectionInput } from "./selection.ts";
import type { DefinitionResult, FrozenMaterial, FrameworkCase, ResultStatus, RunStore, RunSummary, RunTimings, StepResult } from "./types.ts";
import { failureMessage, failureProperty } from "../contracts/value.ts";

const hash = (value: BinaryLike) => createHash("sha256").update(value).digest("hex");
function leaseHelper(root: string) {
  return process.env.SDABLE_BUNDLE_WRITER_LOCK ?? buildWriterLock(root);
}
function recoverAbandonedRuns(root: string, activeRunId: string) {
  const base = path.join(root, ".test-results", "runs");
  for (const name of readdirSync(base)) {
    if (name === activeRunId) continue;
    const file = path.join(base, name, "summary.json");
    if (!existsSync(file)) continue;
    let summary: RunSummary;
    try { summary = JSON.parse(readFileSync(file, "utf8")) as RunSummary; } catch { continue; }
    if (summary.outcome !== "running" || typeof summary.coordinatorPid !== "number" || !Number.isInteger(summary.coordinatorPid)) continue;
    try { process.kill(summary.coordinatorPid, 0); continue; }
    catch (error) { if (failureProperty(error, "code") === "EPERM") continue; }
    summary.outcome = "failed";
    summary.state = "finished";
    summary.endedAt = new Date().toISOString();
    summary.limitations.push("Coordinator ended without a terminal result; this Run is incomplete");
    for (const result of summary.results) if (result.status === "incomplete") result.reason = "Coordinator ended before result was persisted";
    publishBytes(file, `${JSON.stringify(summary, null, 2)}\n`, { mode: "replace" });
    const eventFile = path.join(base, name, "events.jsonl");
    const prior = readFileSync(eventFile, "utf8").trim().split("\n").filter(Boolean).at(-1);
    const sequence = prior ? JSON.parse(prior).sequence + 1 : 1;
    appendBytes(eventFile, `${JSON.stringify({ schemaVersion: summary.schemaVersion, sequence, runId: name, type: "run.recovered-incomplete", time: new Date().toISOString() })}\n`);
  }
}
export function unitLeaves(result: StepResult, unit: TestStep, stepIndex: number, args: string[]): FrameworkCase[] {
  const leaves = [...result.cases];
  if (!leaves.length || ["incomplete", "timed-out", "cancelled", "environment-unavailable"].includes(result.status) ||
      result.status === "failed" && !leaves.some(item => item.status === "failed")) {
    leaves.push({ id: `step:${stepIndex}`, title: [unit.command, ...args].join(" "), status: result.status,
      durationMs: result.durationMs, attempt: 1, granularity: "step", message: result.message });
  }
  return leaves;
}

const resultPriority: ResultStatus[] = ["incomplete", "timed-out", "cancelled", "environment-unavailable", "failed", "skipped", "passed"];
const worstStatus = (statuses: ResultStatus[]): ResultStatus => resultPriority.find(status => statuses.includes(status)) ?? "incomplete";
export function caseReceipt<T extends object>(definition: Pick<TestDefinition, 'id'>, fields: T): T & { definitionId: string; definitionIds: string[] } {
  return { ...fields, definitionId: definition.id, definitionIds: [definition.id] };
}
const ms = (value: number) => Math.max(0, Math.round(value));
const updateTiming = (store: RunStore & { summary: RunSummary & { timings: RunTimings } }, phase: 'build' | 'prepare' | 'queue' | 'execute' | 'cleanup' | 'report', started: number) => { store.summary.timings[`${phase}Ms`] += ms(Date.now() - started); store.persistSummary(); };

function preparationAdmissionFailure(definition: TestDefinition, capabilities: TestDefinition["capabilities"]): { status: ResultStatus; reason: string } | null {
  const disabled = definition.capabilities.filter(value => !capabilities.includes(value));
  if (disabled.length) return { status: "skipped", reason: `Capability excluded by this Run: ${disabled.join(", ")}` };
  if (definition.implementation !== "implemented") return { status: "unimplemented", reason: "No executable implementation" };
  const platforms = definition.conditions.platforms ?? [];
  if (platforms.length && !platforms.some(value => value === process.platform || value === `${process.platform}-${process.arch}`)) return { status: "environment-unavailable", reason: `Platform ${process.platform} not selected` };
  return null;
}

function conditionFailure(definition: TestDefinition, material: FrozenMaterial): { status: ResultStatus; reason: string } | null {
  const conditions = definition.conditions;
  const missingEnv = (conditions.env ?? []).find(name => !process.env[name]);
  if (missingEnv) return { status: "environment-unavailable", reason: `Missing environment variable ${missingEnv}` };
  const escapedFile = (conditions.files ?? []).find(name => {
    const resolved = path.resolve(material.directory, name);
    return resolved !== material.directory && !resolved.startsWith(`${material.directory}${path.sep}`);
  });
  if (escapedFile) return { status: "environment-unavailable", reason: `Prerequisite escapes frozen source: ${escapedFile}` };
  const staleBinding = (material.artifacts?.environmentBindings ?? []).find(binding => {
    if (!(conditions.env ?? []).includes(binding.name) || !(binding.kind === "file" || binding.kind === "frozen-file")) return false;
    try { return hash(readFileSync(binding.kind === 'frozen-file' ? path.join(material.directory, binding.frozenRelative) : binding.path)) !== binding.digest; }
    catch { return true; }
  });
  if (staleBinding) return { status: "environment-unavailable", reason: `External executable changed after material freeze: ${staleBinding.name}` };
  const invalidBinding = (material.artifacts?.environmentBindings ?? []).find(binding => (conditions.env ?? []).includes(binding.name) && binding.kind === "invalid-path");
  if (invalidBinding) return { status: "environment-unavailable", reason: `External executable path unavailable: ${invalidBinding.name}` };
  const missingFile = (conditions.files ?? []).find(name => !existsSync(path.join(material.directory, name)));
  if (missingFile) return { status: "environment-unavailable", reason: `Missing prerequisite file ${missingFile}` };
  const externalFile = (conditions.files ?? []).find(name => {
    const resolved = realpathSync(path.join(material.directory, name));
    return resolved !== material.directory && !resolved.startsWith(`${material.directory}${path.sep}`);
  });
  if (externalFile) return { status: "environment-unavailable", reason: `Prerequisite link escapes frozen source: ${externalFile}` };
  return null;
}

export async function startRun({ root = process.cwd(), selection = "fast", scope, definitionIds, workers = 2, options = {}, report = true, helperPath }: RunSelectionInput & { report?: boolean; helperPath?: string | undefined } = {}) {
  root = path.resolve(root);
  const admission = inspectRunSelection({ root, selection, scope, definitionIds, options, workers });
  if (!admission.canStart) throw new Error("所选范围没有可执行的测试定义，请先维护用例");
  const { catalogRevision, selectedDefinitions: originalSelected, snapshot, options: executionOptions, verificationBasis } = admission;
  const selected = originalSelected.map(item => applyExecutionIntensity(item, executionOptions));
  const basis = gitBasis(root);
  const createdStore = createRunStore({ planId: selection, revision: basis.revision, workingTreeDirty: basis.workingTreeDirty, verificationBasis, definitions: originalSelected, root });
  const { timeoutMs, ...budget } = executionOptions.budget;
  const controller = new AbortController();
  let timedOut = false;
  const timer = setTimeout(() => { timedOut = true; controller.abort(); }, timeoutMs);
  timer.unref?.();
  const store: RunStore & { summary: RunSummary & Required<Pick<RunSummary, "timings" | "caseResults" | "material" | "state">> } = { ...createdStore, summary: Object.assign(createdStore.summary, { state: "queued" as const, coordinatorPid: process.pid, total: selected.length, budget, scope: snapshot, executionOptions, caseResults: [], timings: { buildMs: 0, prepareMs: 0, queueMs: 0, executeMs: 0, cleanupMs: 0, reportMs: 0 }, material: null, results: selected.map(item => ({ definitionId: item.id, status: "incomplete" as const, durationMs: 0, reason: "Queued" })) }) } ;
  for (const notice of admission.diagnostics.filter(item => item.scenarioId)) store.limitation(notice.message + ": " + notice.scenarioId);
  store.persistSummary();
  const completion = Promise.resolve().then(() => {
    const buildAt = Date.now();
    const helper = helperPath ?? leaseHelper(root);
    store.summary.timings.buildMs += ms(Date.now() - buildAt);
    store.persistSummary();
    return withWriterLease(path.join(root, ".test-results", "runs", ".coordinator"), async () => {
    recoverAbandonedRuns(root, store.runId);
    const prepareAt = Date.now();
    store.summary.state = "preparing";
    store.persistSummary();
    let finalOutcome: 'passed' | 'failed' | 'cancelled';
    try {
      if (controller.signal.aborted || Date.now() - Date.parse(store.summary.startedAt) >= timeoutMs) { timedOut ||= !controller.signal.aborted; controller.abort(); throw new Error(timedOut ? "Run time budget exhausted before preparation" : "Cancelled before material preparation"); }
      const expectedSourceDigest = workspaceSourceDigest(root);
      // Keep unavailable checks in the report, but never ask for inputs we did not prepare.
      const admissionById = new Map(admission.definitions.map(item => [item.id, item]));
      const admitted = selected.filter(item => admissionById.get(item.id)!.available);
      const inputs = await prepareMaterialInputs(root, admitted, controller.signal);
      for (const limitation of inputs.limitations) store.limitation(limitation);
      if (controller.signal.aborted) throw new DOMException("Material preparation cancelled", "AbortError");
      if (workspaceSourceDigest(root) !== expectedSourceDigest) throw new Error("Source changed while preparing material inputs");
      const frozenDefinitions = admitted.filter(definition =>
        !definition.materialInputs.some(owner => inputs.unavailable[owner]));
      const material = freezeMaterial(root, store.directory, frozenDefinitions, { helperPath: helper, expectedSourceDigest, materialInputRoots: inputs.roots, materialInputFiles: inputs.files, materialInputPlacements: inputs.placements, environmentBindings: inputs.environmentBindings });
      if (material.revision !== basis.revision) throw new Error("Git HEAD changed while freezing material");
      const fresh = loadCatalog(material.directory);
      if (fresh.revision !== catalogRevision) throw new Error("Catalog changed while freezing material");
      const frozenOwners = [...new Set([openSpecRuntimeOwner, ...frozenDefinitions.flatMap(definition => definition.materialInputs)])];
      const frozenEnvironment = materialInputEnvironment(material, frozenOwners, process.env);
      const frozenSelection = inspectRunSelection({
        root: material.directory,
        selection,
        scope: snapshot.selector,
        options: executionOptions,
        workers,
        environment: frozenEnvironment,
      });
      if (JSON.stringify(frozenSelection.selectedDefinitions) !== JSON.stringify(originalSelected)) throw new Error("Frozen Definition selection differs from validated Catalog");
      if (JSON.stringify(frozenSelection.verificationBasis) !== JSON.stringify(store.summary.verificationBasis)) throw new Error("Frozen Spec or Coverage basis differs from validated selection");
      if (Date.now() - Date.parse(store.summary.startedAt) >= timeoutMs) { timedOut = true; controller.abort(); }
      store.summary.material = material;
      store.summary.artifactDigest = material.digest;
      store.event("run.started", { planId: selection, total: selected.length, verificationBasis: store.summary.verificationBasis, revision: basis.revision, workingTreeDirty: basis.workingTreeDirty, artifactDigest: material.digest, platform: store.summary.platform });
      updateTiming(store, "prepare", prepareAt);
      store.summary.state = "running";
      store.persistSummary();
      const record = (definition: TestDefinition, status: ResultStatus, durationMs: number, reason?: string) => {
        if (timedOut && status === "cancelled") { status = "timed-out"; reason = "Run time budget exhausted"; }
        const result = store.summary.results.find(item => item.definitionId === definition.id)!;
        const ownCases = store.summary.caseResults.filter(item => item.definitionIds.includes(definition.id));
        const caseCounts = Object.fromEntries([...new Set(ownCases.map(item => item.status))].map(value => [value, ownCases.filter(item => item.status === value).length]));
        Object.assign(result, { status, durationMs: ms(durationMs), reason, caseCounts });
        store.summary.completed += 1;
        store.persistSummary();
        store.event("definition.finished", { definitionId: definition.id, status, durationMs: result.durationMs, reason });
        return result;
      };
      const execute = async (definition: TestDefinition, forcedStatus?: ResultStatus, forcedReason?: string): Promise<DefinitionResult> => {
        const started = Date.now();
        store.event("definition.started", { definitionId: definition.id, title: definition.title, layer: definition.layer, coverage: definition.coverage });
        const admissionBlocked = preparationAdmissionFailure(definition, executionOptions.capabilities);
        const unavailableOwner = definition.materialInputs.find(owner => inputs.unavailable[owner]);
        const blocked: { status: ResultStatus; reason?: string | undefined } | null = admissionBlocked ?? (forcedStatus ? { status: forcedStatus, reason: forcedReason } : unavailableOwner ? { status: "environment-unavailable", reason: inputs.unavailable[unavailableOwner]?.message } : conditionFailure(definition, material));
        if (blocked) return record(definition, blocked.status, 0, blocked.reason);
        let status: ResultStatus = "passed";
        let reason: string | undefined;
        let definitionBuildMs = 0;
        for (const [stepIndex, step] of definition.steps.entries()) {
          if (controller.signal.aborted) { status = "cancelled"; reason = "Run cancelled"; break; }
          const expanded = step.args.map(arg => arg.replace(/\$\{([^}]+)\}/g, (_match: string, name: string) => definition.parameters[name]!));
          store.event("step.started", { definitionId: definition.id, stepIndex, command: [step.command, ...expanded].join(" ") });
          const unitResults: StepResult[] = [];
          const processRepeats = step.adapter === "process" ? step.repeat ?? 1 : 1;
          for (let repeatIndex = 1; repeatIndex <= processRepeats; repeatIndex++) {
            if (controller.signal.aborted) {
              unitResults.push({ status: "cancelled", cases: [], durationMs: 0, message: "Run cancelled before remaining repetitions" });
              break;
            }
            const identity = randomUUID();
            let result: StepResult;
            try {
              result = await executeStep(step, definition, {
                store, material, directory: store.directory, root, signal: controller.signal,
                workers: Math.min(budget.cpu, budget.workers), stepIndex, executionId: identity,
                failurePolicy: executionOptions.failurePolicy,
              });
            } catch (error) {
              result = { status: "incomplete", cases: [], durationMs: 0, message: failureMessage(error) };
            }
            unitResults.push(result);
            for (const leaf of unitLeaves(result, step, stepIndex, expanded)) {
              const attempt = step.adapter === "process" ? repeatIndex : leaf.attempt;
              const entry = caseReceipt(definition, {
                caseId: `${identity}:${leaf.id}:${attempt}`, stepIndex, title: leaf.title,
                status: leaf.status, durationMs: ms(leaf.durationMs), framework: step.adapter,
                source: leaf.source ?? step.source, message: leaf.message ?? result.message,
                expectedSkipped: leaf.expectedSkipped === true, skipReason: leaf.skipReason,
                attempt, granularity: leaf.granularity ?? "case",
              });
              store.summary.caseResults.push(entry);
              store.event("case.finished", { caseId: entry.caseId, definitionId: definition.id, stepIndex,
                status: entry.status, attempt: entry.attempt, granularity: entry.granularity });
            }
            if (executionOptions.failurePolicy === "stop" && result.status !== "passed") break;
          }
          const stepBuildMs = unitResults.reduce((sum, result) => sum + (result.buildMs ?? 0), 0);
          const stepCleanupMs = unitResults.reduce((sum, result) => sum + (result.cleanupMs ?? 0), 0);
          store.summary.timings.buildMs += stepBuildMs;
          definitionBuildMs += stepBuildMs;
          store.summary.timings.cleanupMs += stepCleanupMs;
          const stepStatus = worstStatus(unitResults.map(result => result.status));
          const stepDurationMs = unitResults.reduce((sum, result) => sum + result.durationMs, 0);
          store.event("step.finished", { definitionId: definition.id, stepIndex, status: stepStatus, durationMs: stepDurationMs, cleanup: unitResults.map(result => result.cleanup).filter(item => item?.present || !item?.complete) });
          store.persistSummary();
          if (stepStatus !== "passed") { status = stepStatus; reason = unitResults.find(result => result.status === stepStatus)?.message; break; }
        }
        const durationMs = Date.now() - started;
        store.summary.timings.executeMs += ms(durationMs - definitionBuildMs);
        return record(definition, status, durationMs, reason);
      };
      let stopped = false;
      let providerCalls = 0;
      for (const definition of selected) {
        if (controller.signal.aborted || stopped) {
          record(definition, controller.signal.aborted ? "cancelled" : "incomplete", 0,
            controller.signal.aborted ? "Run cancelled before dispatch" : "Run stopped after failure");
          continue;
        }
        const initial = admissionById.get(definition.id)!;
        const available = initial.available ? definitionAvailability(definition, { ...executionOptions, repeat: 1 }, material.directory) : initial;
        const overCalls = providerCalls + definition.resources.providerCalls > budget.providerCalls;
        const result = await execute(definition, !available.available || overCalls ? "environment-unavailable" : undefined,
          !available.available ? available.reason : overCalls ? "Provider call budget exhausted" : undefined);
        if (available.available && !overCalls) providerCalls += definition.resources.providerCalls;
        stopped = executionOptions.failurePolicy === "stop" && result.status !== "passed";
      }
      finalOutcome = timedOut ? "failed" : controller.signal.aborted ? "cancelled"
        : store.summary.results.every(item => item.status === "passed") ? "passed" : "failed";
    } catch (error) {
      if (store.summary.state === "preparing") {
        updateTiming(store, "prepare", prepareAt);
        store.event("material.preparation.failed", { error: errorDiagnostics(error) });
      }
      store.limitation(`Run coordinator failed: ${failureMessage(error)}`);
      for (const result of store.summary.results) if (result.status === "incomplete" && result.reason === "Queued") {
        result.reason = `Coordinator failed: ${failureMessage(error)}`;
        if (controller.signal.aborted) { result.status = timedOut ? "timed-out" : "cancelled"; store.summary.completed += 1; }
      }
      finalOutcome = timedOut ? "failed" : controller.signal.aborted ? "cancelled" : "failed";
    }
    const cleanupAt = Date.now();
    try {
      rmSync(path.join(store.directory, "cargo-target"), { recursive: true, force: true });
    } catch (error) { store.limitation(`Derived Cargo cache cleanup failed: ${failureMessage(error)}`); }
    updateTiming(store, "cleanup", cleanupAt);
    if (timedOut) store.limitation("Run time budget exhausted");
    store.summary.state = "finished";
    store.finish(finalOutcome);
    if (report) {
      const reportAt = Date.now();
      try { await generateAllureReport(store.directory, { helperPath: helper }); }
      catch (error) { store.limitation(`Report unavailable: ${failureMessage(error)}`); }
      updateTiming(store, "report", reportAt);
    }
    return store.summary;
    }, { helperPath: helper, waitMs: Math.min(60_000, timeoutMs) });
  }).catch(error => {
    if (store.summary.outcome === "running") {
      store.limitation(`Run admission failed: ${failureMessage(error)}`);
      for (const result of store.summary.results) if (result.reason === "Queued") result.reason = `Run admission failed: ${failureMessage(error)}`;
      store.summary.state = "finished";
      store.finish(timedOut ? "failed" : controller.signal.aborted ? "cancelled" : "failed");
    }
    return store.summary;
  });
  const settled = completion.finally(() => clearTimeout(timer));
  return { runId: store.runId, directory: store.directory, completion: settled, cancel: () => controller.abort() };
}
