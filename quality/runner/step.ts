import { setInterval as interval } from "node:timers/promises";
import { spawn } from "node:child_process";
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { randomUUID } from "node:crypto";
import { parseVitestCases } from "./adapters/vitest-results.ts";
import { cleanupNativeResources } from "./native-cleanup.ts";
import { allocateTemporaryStorage } from "./temporary-storage.ts";
import { materialInputEnvironment } from "../material-inputs/index.ts";
import { productMaterialFromEnvironment } from "../material-inputs/product-materials.ts";
import { cargoJobsOverride, vitestControlOverride } from "../catalog/execution-budget.ts";
import { deferredRustTests } from "../deferred/service-preview.ts";

import { groupAlive, stopTree } from "./process-tree.ts";
import type { TestStep } from "../catalog/types.ts";
import type { FrameworkCase, ParsedCases, StepContext, StepResult, FrozenMaterial, StepDefinition } from "./types.ts";
import { failureMessage } from "../contracts/value.ts";
const marker = "case";
const interpolate = (value: string, parameters: Record<string, string>) => value.replace(/\$\{([^}]+)\}/g, (_match: string, key: string) => {
  if (!Object.hasOwn(parameters, key)) throw new Error(`Unbound parameter: ${key}`);
  return parameters[key]!;
});
const allocatedCpu = (definition: StepDefinition, workers: number) => Math.max(1, Math.min(workers, definition.resources?.cpu ?? 1));

function frozenTool(material: Pick<FrozenMaterial, 'directory'> & Partial<FrozenMaterial>, name: string) {
  const relative = `.runner-tools/${name}`;
  return material.artifacts?.tools?.some(item => item.path === relative) ? path.join(material.directory, relative) : null;
}

function commandFor(step: TestStep, definition: StepDefinition, { material, directory, workers, executionId, failurePolicy }: Omit<StepContext, 'store'> & { executionId: string }) {
  const args = step.args.map(value => interpolate(value, definition.parameters));
  const env = Object.fromEntries(Object.entries(step.env ?? {}).map(([key, value]) => [key, interpolate(value, definition.parameters)]));
  const resultFile = path.join(directory, `cases-${executionId}.jsonl`);
  const testWorkers = allocatedCpu(definition, workers);
  const output = { command: step.command === "node" ? process.execPath : step.command, args, env, resultFile };
  if (step.adapter === "vitest") {
    output.command = process.execPath;
    const requestFile = path.join(directory, `vitest-${executionId}.json`);
    writeFileSync(requestFile, JSON.stringify({ workers: testWorkers, args, repeats: (step.repeat ?? 1) - 1, bail: failurePolicy === "stop" ? 1 : 0, resultFile }));
    output.args = [path.join(material.directory, "quality/runner/adapters/vitest-entry.ts"), requestFile];
  } else if (step.adapter === "cargo-test") {
    const separator = args.indexOf("--");
    const cargoArgs = separator < 0 ? args.slice(1) : args.slice(1, separator);
    const testArgs = separator < 0 ? ["--"] : args.slice(separator);
    testArgs.push(...deferredRustTests.flatMap(name => ["--skip", name]));
    const configPath = path.join(directory, `nextest-${executionId}.toml`);
    output.args = ["nextest", "run", ...cargoArgs, `--test-threads=${testWorkers}`, "--retries=0", failurePolicy === "stop" ? "--fail-fast" : "--no-fail-fast", `--stress-count=${step.repeat ?? 1}`, "--config-file", configPath, "--profile", "workbench", ...testArgs];
    output.resultFile = path.join(directory, `junit-${executionId}.xml`);
    const config = `[profile.workbench.junit]\npath = "${output.resultFile}"\nreport-skipped = "none"\nflaky-fail-status = "failure"\n`;
    writeFileSync(configPath, config);
  }
  return output;
}

interface CargoTest {
  "@_name"?: string; "@_classname"?: string; "@_time"?: number | string;
  skipped?: string | { "@_message"?: string };
  failure?: { "@_message"?: string }; error?: { "@_message"?: string };
}
interface CargoSuite { "@_name"?: string; "@_tests"?: number | string; testcase?: CargoTest | CargoTest[] }
interface CargoReport { testsuites?: { "@_tests"?: number | string; testsuite?: CargoSuite | CargoSuite[] }; testsuite?: CargoSuite | CargoSuite[] }

export async function parseCargoCases(file: string): Promise<ParsedCases> {
  if (!existsSync(file)) return { cases: [], complete: false, success: false };
  const { XMLParser, XMLValidator } = await import("fast-xml-parser");
  const source = readFileSync(file, "utf8");
  if (XMLValidator.validate(source) !== true) return { cases: [], complete: false, success: false };
  const xml: CargoReport = new XMLParser({ ignoreAttributes: false, attributeNamePrefix: "@_", preserveOrder: false }).parse(source);
  const suites = xml.testsuites?.testsuite ?? xml.testsuite;
  const all = (Array.isArray(suites) ? suites : [suites]).filter((suite): suite is CargoSuite => Boolean(suite));
  const cases = all.flatMap(suite => {
    const tests = suite.testcase ? Array.isArray(suite.testcase) ? suite.testcase : [suite.testcase] : [];
    return tests.map((test): FrameworkCase => {
      const skipped = Object.hasOwn(test, "skipped");
      const skipMessage = skipped && typeof test.skipped === "object" ? test.skipped["@_message"] : undefined;
      const failed = ["failure", "error", "flakyFailure", "flakyError", "rerunFailure", "rerunError"].some(key => Object.hasOwn(test, key));
      return {
        kind: marker, id: `${suite["@_name"] ?? "suite"}::${test["@_classname"] ?? ""}::${test["@_name"] ?? ""}`,
        title: test["@_name"] ?? "unnamed Rust test", source: suite["@_name"],
        status: failed ? "failed" : skipped ? "skipped" : "passed", expectedSkipped: skipped && /ignored/i.test(skipMessage ?? ""), skipReason: skipMessage,
        durationMs: Math.max(0, Math.round(Number(test["@_time"] ?? 0) * 1000)),
        attempt: Number(/@stress-(\d+)$/.exec(suite["@_name"] ?? "")?.[1] ?? 0) + 1,
        message: test.failure?.["@_message"] ?? test.error?.["@_message"],
      };
    });
  });
  const complete = cases.length > 0;
  return { cases, complete, success: complete && cases.every(row => row.status === "passed" || row.expectedSkipped) };
}

export async function executeStep(step: TestStep, definition: StepDefinition, context: StepContext): Promise<StepResult> {
  const { store, material, directory, root, signal, workers, stepIndex, executionId, failurePolicy } = context;
  const jobsOverride = cargoJobsOverride(step, definition.parameters);
  if (jobsOverride) {
    return { status: "incomplete", cases: [], durationMs: 0, message: `Cargo build jobs are owned by the Run CPU budget; remove ${jobsOverride}, which could override that budget` };
  }
  const vitestOverride = vitestControlOverride(step, definition.parameters);
  if (vitestOverride) return { status: "incomplete", cases: [], durationMs: 0, message: `Vitest execution controls belong to the Runner; remove ${vitestOverride}` };
  if (path.isAbsolute(step.command) && (step.command === root || step.command.startsWith(`${root}${path.sep}`))) {
    return { status: "environment-unavailable", cases: [], durationMs: 0, message: "Command points into mutable source instead of frozen material" };
  }
  const receiptId = executionId ?? randomUUID();
  if (!/^[A-Za-z0-9_-]+$/.test(receiptId)) throw new Error("Invalid execution identity for framework receipts");
  const configured = commandFor(step, definition, { material, directory, root, stepIndex, workers, executionId: receiptId, failurePolicy });
  const resourceDirectory = path.join(directory, "resources", receiptId);
  mkdirSync(resourceDirectory, { recursive: true, mode: 0o700 });
  let env: NodeJS.ProcessEnv = { ...process.env, ...configured.env, CARGO_BUILD_JOBS: String(allocatedCpu(definition, workers)), CARGO_TARGET_DIR: path.join(directory, "cargo-target"), PATH: `${path.join(material.directory, "node_modules/.bin")}${path.delimiter}${process.env.PATH ?? ""}`, SDABLE_TEST_RESOURCE_DIR: resourceDirectory };
  const writerLock = frozenTool(material, "bundle-writer-lock");
  if (writerLock) {
    env.SDABLE_BUNDLE_WRITER_LOCK = writerLock;
    env.SDABLE_TEST_BUNDLE_WRITER_LOCK = writerLock;
  }
  for (const binding of material.artifacts?.environmentBindings ?? []) {
    if (binding.kind === "frozen-file") env[binding.name] = path.join(material.directory, binding.frozenRelative);
  }
  try {
    env = materialInputEnvironment(material, definition.materialInputs ?? [], env);
    if (step.adapter === "cargo-test") {
      const descriptor = productMaterialFromEnvironment("cargo-nextest", env, material.directory);
      const executable = descriptor.paths["cargo-nextest"];
      if (!executable) throw new Error("Missing cargo-nextest executable in material descriptor");
      configured.command = path.join(material.directory, executable);
    }
  }
  catch (error) { return { status: "environment-unavailable", cases: [], durationMs: 0, message: failureMessage(error) }; }
  let temporary;
  try { temporary = allocateTemporaryStorage(env); }
  catch (error) {
    return { status: "environment-unavailable", cases: [], durationMs: 0, message: `Temporary storage allocation failed: ${failureMessage(error)}` };
  }
  Object.assign(env, temporary.environment);
  const temporaryReceipt = path.join(resourceDirectory, "temporary.json");
  const recordTemporary = (facts: Record<string, unknown>) => {
    const value = { executionId: receiptId, directory: temporary.directory, ...facts };
    writeFileSync(temporaryReceipt, `${JSON.stringify(value)}\n`, { mode: 0o600 });
    store.event("execution.temporary", { definitionId: definition.id, stepIndex, ...value });
  };
  recordTemporary({ state: "allocated" });
  const executionLog = executionId ? path.join(directory, "execution-logs", executionId) : null;
  if (executionLog) {
    mkdirSync(path.dirname(executionLog), { recursive: true });
    writeFileSync(`${executionLog}.stdout`, "");
    writeFileSync(`${executionLog}.stderr`, "");
  }
  store.appendOutput("stdout", definition.id, stepIndex, "");
  store.appendOutput("stderr", definition.id, stepIndex, "");
  const started = Date.now();
  const stdout: string[] = [];
  let bytes = 0;
  let timedOut = false;
  let cancelled = false;
  let spawnError: Error | null = null;
  let stderrTail = "";
  let buildMs = 0;
  let cleanupStarted: number | null = null;
  let forceKillTimer: NodeJS.Timeout | undefined;
  const child = spawn(configured.command, configured.args, { cwd: material.directory, env, detached: process.platform !== "win32", stdio: ["ignore", "pipe", "pipe"] });
  const armForceKill = () => {
    forceKillTimer ??= setTimeout(() => { if (groupAlive(child.pid)) stopTree(child, "SIGKILL"); }, 2000);
    forceKillTimer.unref();
  };
  const terminate = () => { cancelled = true; cleanupStarted ??= Date.now(); child.kill("SIGTERM"); armForceKill(); };
  signal?.addEventListener("abort", terminate, { once: true });
  if (signal?.aborted) terminate();
  const timeout = setTimeout(() => { timedOut = true; cleanupStarted ??= Date.now(); child.kill("SIGTERM"); armForceKill(); }, definition.timeoutMs);
  for (const stream of ["stdout", "stderr"] as const) child[stream].on("data", (chunk: Buffer) => {
    const value = chunk.toString();
    store.appendOutput(stream, definition.id, stepIndex, value);
    if (executionLog) appendFileSync(`${executionLog}.${stream}`, value);
    store.event("step.output", { definitionId: definition.id, stepIndex, stream, bytes: chunk.length });
    if (stream === "stderr" && step.adapter === "cargo-test" && buildMs === 0) {
      stderrTail = (stderrTail + value).slice(-4096);
      if (/Finished `test` profile/.test(stderrTail)) buildMs = Date.now() - started;
    }
    if (stream === "stdout" && bytes < 1024 * 1024) { stdout.push(value); bytes += chunk.length; }
  });
  child.once("error", error => { spawnError = error; });
  const exit = await new Promise<{ code: number | null; terminationSignal: NodeJS.Signals | null }>(resolve => child.once("close", (code, terminationSignal) => resolve({ code, terminationSignal })));
  clearTimeout(timeout);
  signal?.removeEventListener("abort", terminate);
  if (groupAlive(child.pid)) {
    cleanupStarted ??= Date.now();
    for (const stopSignal of [timedOut || cancelled ? "SIGKILL" : "SIGTERM", "SIGKILL"] as const) {
      if (!groupAlive(child.pid)) break;
      stopTree(child, stopSignal);
      if (!groupAlive(child.pid)) break;
      const waitSignal = AbortSignal.timeout(2000);
      try {
        for await (const _tick of interval(25, undefined, { signal: waitSignal })) {
          if (!groupAlive(child.pid)) break;
        }
      } catch (error) {
        if (!(error instanceof Error && error.name === "AbortError" && waitSignal.aborted && error.cause === waitSignal.reason)) throw error;
      }
    }
  }
  if (forceKillTimer) clearTimeout(forceKillTimer);
  const nativeCleanupAt = Date.now();
  const requiresNativeReceipt = step.adapter === "cargo-test" && step.args.includes("--ignored") && (definition.capabilities ?? []).some(item => item === "native" || item === "upgrade");
  const cleanup = await cleanupNativeResources(resourceDirectory, {
    temporaryRoot: temporary.directory,
    required: requiresNativeReceipt && !spawnError,
  });

  if (groupAlive(child.pid)) {
    cleanup.complete = false;
    cleanup.errors.push("Process group cleanup unconfirmed");
  }
  const retainsEvidence = (definition.capabilities ?? []).some(item => item === "native" || item === "upgrade") || cleanup.present;
  const temporaryResult = temporary.finish({
    stopped: cleanup.complete,
    retain: retainsEvidence ? "Native execution evidence retained" : process.platform === "win32" ? "Windows process-tree cleanup is not verified" : undefined,
  });
  if (temporaryResult.error) {
    cleanup.complete = false;
    cleanup.errors.push(temporaryResult.error);
  }
  recordTemporary({ state: "finished", ...temporaryResult });
  const durationMs = Date.now() - started;
  const cleanupMs = (cleanupStarted === null ? 0 : Date.now() - cleanupStarted) + (cleanupStarted === null ? Date.now() - nativeCleanupAt : 0);
  const cleanupMessage = cleanup.complete ? undefined : `Execution cleanup unconfirmed: ${cleanup.errors.join("; ")}`;
  if (timedOut || cancelled) {
    let partial: Pick<ParsedCases, 'cases'> = { cases: [] };
    try {
      if (step.adapter === "vitest") partial = parseVitestCases(configured.resultFile);
      else if (step.adapter === "cargo-test") partial = await parseCargoCases(configured.resultFile);
    } catch {  }
    const residue = groupAlive(child.pid) ? "; process group cleanup unconfirmed" : "";
    return { status: cleanup.complete && !residue ? timedOut ? "timed-out" : "cancelled" : "incomplete", cases: partial.cases, durationMs, buildMs, cleanupMs, cleanup, message: cleanupMessage ?? `${timedOut ? "Step exceeded timeout" : "Run cancelled"}${residue}` };
  }
  if (spawnError) return { status: cleanup.complete ? "environment-unavailable" : "incomplete", cases: [], durationMs, buildMs, cleanupMs, cleanup, message: cleanupMessage ?? (spawnError as Error).message };
  const expected = step.expected ?? { exitCode: 0 };
  const outputMatch = !expected.stdoutIncludes || stdout.join("").includes(expected.stdoutIncludes);
  let parsed: ParsedCases = { cases: [], complete: true };
  if (step.adapter === "vitest") {
    parsed = parseVitestCases(configured.resultFile);
    if ((step.repeat ?? 1) > 1) for (const item of parsed.cases) {
      item.message = [item.message, `Vitest aggregate result for ${step.repeat} runs`].filter(Boolean).join("\n");
    }
  }
  if (step.adapter === "cargo-test") parsed = await parseCargoCases(configured.resultFile);
  const isFramework = step.adapter !== "process";
  const complete = !isFramework || parsed.complete && (step.adapter === "vitest" || parsed.cases.length > 0);
  const leafStatuses = new Set(parsed.cases.map(item => item.status));
  const status = !complete ? "incomplete"
    : leafStatuses.has("timed-out") ? "timed-out"
    : leafStatuses.has("cancelled") ? "cancelled"
    : exit.code !== expected.exitCode || !outputMatch || step.adapter === "vitest" && parsed.success === false || leafStatuses.has("failed") ? "failed"
    : parsed.cases.some(item => item.status === "skipped" && !item.expectedSkipped) || isFramework && !parsed.cases.some(item => item.status === "passed") ? "skipped" : "passed";
  const nativeIdentityMissing = status === "passed" && requiresNativeReceipt && !cleanup.identityComplete;
  return { status: cleanup.complete && !nativeIdentityMissing ? status : "incomplete", cases: parsed.cases, durationMs, buildMs, cleanupMs, cleanup, exitCode: exit.code,
    message: cleanupMessage ?? parsed.message ?? (nativeIdentityMissing ? "Native execution did not publish complete Cua, Node and Preview identities" : !complete ? "Framework result missing or incomplete" : !outputMatch ? "Expected stdout fragment missing" : undefined) };
}
