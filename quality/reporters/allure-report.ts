import { withWriterLease } from "@sdable/node-operations/writer-lease";
import { buildWriterLock } from "../../tooling/build/src/writer-lock-helper.ts";
import { publishBytes, syncParent } from "@sdable/node-operations/publication";
import { execFile, spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { promisify } from "node:util";
import { randomUUID } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, realpathSync, renameSync, rmSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { exportAllureResults, readReportRun } from "./allure-results.ts";
import { redactText, rejectRetiredReporterConfiguration } from "./report-files.ts";

import { planLabel } from "./report-labels.ts";

const projectRoot = fileURLToPath(new URL("../..", import.meta.url));
export const allureVersion = "3.16.0";
const generate = promisify(execFile);
const require = createRequire(import.meta.url);
const allurePackageRoot = path.dirname(path.dirname(require.resolve("allure")));
const defaultCli = path.join(allurePackageRoot, "cli.js");

import { failureMessage, failureProperty } from "../contracts/value.ts";

function writeStatus(directory: string, status: Record<string, unknown>, basis: Buffer | null) {
  const target = path.join(directory, "report-status.json");
  const current = existsSync(target) ? readFileSync(target) : null;
  if (current === null ? basis !== null : basis === null || !current.equals(basis)) {
    throw Object.assign(new Error("Report status changed outside its owner"), { storageConflict: true });
  }
  publishBytes(target, JSON.stringify({ ...status, generatedAt: new Date().toISOString(), generator: `allure@${allureVersion}` }, null, 2), { mode: existsSync(target) ? "replace" : "createNew" });
}

export function resolveRunDirectory(reference = "latest", root = projectRoot) {
  const runs = path.join(root, ".test-results/runs");
  let id: string | undefined = reference;
  if (id === "latest") {
    id = readdirSync(runs).filter((name) => existsSync(path.join(runs, name, "summary.json"))).sort().at(-1);
    if (!id) throw new Error("No local test Runs; execute pnpm check first");
  }
  if (!/^[a-zA-Z0-9_-]+$/.test(id)) throw new Error("Expected a Run ID or latest, not a file path");
  const directory = realpathSync(path.join(runs, id));
  if (path.dirname(directory) !== realpathSync(runs)) throw new Error("Run directory escapes the local Run store");
  return directory;
}

export async function generateAllureReport(directory: string, { cli = defaultCli, env = process.env, helperPath, waitMs = 15000 }: { cli?: string; env?: NodeJS.ProcessEnv; helperPath?: string; waitMs?: number } = {}) {
  rejectRetiredReporterConfiguration(env);
  return withWriterLease(path.join(directory, "report-status.json"), () => generateOwnedReport(directory, { cli, env }), {
    helperPath: helperPath ?? buildWriterLock(projectRoot), waitMs,
  });
}

async function generateOwnedReport(directory: string, { cli, env }: { cli: string; env: NodeJS.ProcessEnv }) {
  const statusPath = path.join(directory, "report-status.json");
  const basis = existsSync(statusPath) ? readFileSync(statusPath) : null;
  const generation = `.allure-${randomUUID()}`;
  const staging = path.join(directory, generation);
  try {
    const installed = JSON.parse(readFileSync(path.join(path.dirname(defaultCli), "package.json"), "utf8"));
    if (installed.version !== allureVersion) throw new Error(`Expected allure@${allureVersion}; install the locked dependencies`);
    const resultsDirectory = path.join(staging, "results");
    const { run, results, limitations } = exportAllureResults(directory, resultsDirectory);
    const config = {
      name: redactText(`Sdable 测试报告 · ${planLabel(run.planId)} · ${run.runId}`),
      open: false,
      appendHistory: false,
      plugins: { awesome: { options: { singleFile: true, reportLanguage: "zh", publish: false } } },
    };
    const configPath = path.join(staging, "allurerc.json");
    publishBytes(configPath, JSON.stringify(config), { mode: "createNew" });
    try {
      await generate(process.execPath, [cli, "generate", resultsDirectory, "--config", configPath, "--output", path.join(staging, "report")], {
        cwd: staging, env, encoding: "utf8", timeout: 120_000, maxBuffer: 1024 * 1024,
      });
    } catch (error) { throw new Error(`Allure generation failed: ${failureProperty(error, 'stderr') || failureMessage(error)}`); }
    if (!existsSync(path.join(staging, "report/index.html"))) throw new Error("Allure did not produce index.html");
    const published = path.join(directory, "reports", generation.slice(1));
    mkdirSync(path.dirname(published), { recursive: true });
    renameSync(staging, published);
    try { syncParent(published); }
    catch (error) { if (error && typeof error === 'object') Object.assign(error, { commitUncertain: true }); throw error; }
    const reportPath = path.join(published, "report/index.html");
    writeStatus(directory, { status: "passed", runId: run.runId, reportPath, limitations, counts: Object.fromEntries(["passed", "failed", "broken", "skipped"].map((status) => [status, results.filter((result) => result.status === status).length])) }, basis);
    return reportPath;
  } catch (error) {
    rmSync(staging, { recursive: true, force: true });
    if (!failureProperty(error, 'commitUncertain') && !failureProperty(error, 'storageConflict')) {
      writeStatus(directory, { status: "failed", error: redactText(failureMessage(error)) }, basis);
    }
    throw error;
  }
}

export function openAllureReport(reportPath: string) {
  const command = process.platform === "darwin" ? "open" : process.platform === "win32" ? "explorer.exe" : "xdg-open";
  const opened = spawnSync(command, [reportPath], { encoding: "utf8" });
  if (opened.error || opened.status !== 0) throw new Error(`Could not open report: ${opened.error?.message ?? opened.stderr}`);
}

export async function reportCommand(args: string[], root = projectRoot) {
  if (args.some((arg) => arg.startsWith("--") && arg !== "--open") || args.filter((arg) => arg !== "--open").length > 1) {
    throw new Error("Usage: pnpm check -- report [latest|RUN_ID] [--open]");
  }
  const directory = resolveRunDirectory(args.find((arg) => arg !== "--open") ?? "latest", root);
  readReportRun(directory);
  const reportPath = await generateAllureReport(directory);
  console.log(`Allure report: ${reportPath}`);
  if (args.includes("--open")) openAllureReport(reportPath);
  return reportPath;
}
