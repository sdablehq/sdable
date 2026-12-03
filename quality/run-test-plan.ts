import { repositoryRoot } from "./config/test-paths.ts";
import process from "node:process";
import { testDefinitions, testPlans } from "./test-catalog.ts";
import { resolveTestSelection } from "./test-plan-selection.ts";
import { reportCommand } from "./reporters/allure-report.ts";
import { rejectRetiredReporterConfiguration } from "./reporters/report-files.ts";
import { buildCoverageMatrix, renderCoverageMatrix } from "./coverage-report.ts";
import { startRun } from "./runner/execution.ts";
import { isDeferredDefinition } from "./deferred/service-preview.ts";

import { failureMessage } from "./contracts/value.ts";

const args = process.argv[2] === "--" ? process.argv.slice(3) : process.argv.slice(2);
const selection = resolveTestSelection(args);
rejectRetiredReporterConfiguration();

function executionOptions(flags: string[]) {
  const options = { workers: 2, report: true };
  const seen = new Set();
  for (let index = 0; index < flags.length; index++) {
    const flag = flags[index]!;
    if (seen.has(flag)) throw new Error(`Duplicate option: ${flag}`);
    seen.add(flag);
    if (flag === "--workers") {
      const value = flags[++index];
      if (!/^[1-9][0-9]*$/.test(value ?? "") || Number(value) > 64) throw new Error("--workers requires an integer from 1 to 64");
      options.workers = Number(value);
    } else if (flag === "--no-report") options.report = false;
    else throw new Error(`Unknown option: ${flag}`);
  }
  return options;
}

try {
  if (selection === "report") {
    await reportCommand(args.slice(1));
  } else if (selection === "--list" || selection === "list") {
    if (args.length !== 1) throw new Error("list does not accept options");
    console.log("Plans:");
    for (const [id, testIds] of Object.entries(testPlans)) console.log(`  ${id.padEnd(16)} ${testIds.length} checks`);
    console.log("\nChecks:");
    for (const definition of testDefinitions) console.log(`  ${definition.id.padEnd(28)} ${definition.layer.padEnd(16)} ${definition.title}${isDeferredDefinition(definition.id) ? " [deferred]" : definition.live ? " [live]" : ""}`);
  } else if (selection === "coverage") {
    if (args.length !== 1) throw new Error("coverage does not accept options");
    console.log(renderCoverageMatrix(buildCoverageMatrix(testDefinitions, repositoryRoot)));
  } else {
    const one = testDefinitions.some(definition => definition.id === selection) ? selection : null;
    if (one && isDeferredDefinition(one)) throw new Error(`首版暂缓执行：${one}`);
    const plan = one ? "full" : selection;
    const options = executionOptions(args.slice(args[0] === selection ? 1 : 0));
    const handle = await startRun({ root: repositoryRoot, selection: plan, definitionIds: one ? [one] : undefined, ...options });
    let interrupted: 'SIGINT' | 'SIGTERM' | undefined;
    const onInterrupt = () => { interrupted ??= "SIGINT"; handle.cancel(); };
    const onTerminate = () => { interrupted ??= "SIGTERM"; handle.cancel(); };
    process.on("SIGINT", onInterrupt);
    process.on("SIGTERM", onTerminate);
    try {
      const summary = await handle.completion;
      console.log(`${summary.outcome.toUpperCase()} ${selection}: ${summary.completed}/${summary.total} checks`);
      console.log(`Run evidence: ${handle.directory}`);
      process.exitCode = interrupted === "SIGINT" ? 130 : interrupted === "SIGTERM" ? 143 : summary.outcome === "passed" ? 0 : 1;
    } finally {
      process.off("SIGINT", onInterrupt);
      process.off("SIGTERM", onTerminate);
    }
  }
} catch (error) {
  console.error(failureMessage(error));
  process.exitCode = 1;
}
