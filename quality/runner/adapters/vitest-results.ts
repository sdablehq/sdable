import { existsSync, readFileSync } from "node:fs";
import type { JsonTestResults } from "vitest/node";
import type { FrameworkCase, ParsedCases } from "../types.ts";

export function parseVitestCases(file: string): ParsedCases {
  if (!existsSync(file)) return { cases: [], complete: false, success: false };
  let report: JsonTestResults;
  try { report = JSON.parse(readFileSync(file, "utf8")); }
  catch { return { cases: [], complete: false, success: false }; }
  if (!Array.isArray(report.testResults) || typeof report.success !== "boolean") {
    return { cases: [], complete: false, success: false };
  }
  const cases: FrameworkCase[] = report.testResults.flatMap(module =>
    module.assertionResults.map((test, index) => ({
      id: `${module.name}:${test.fullName}:${index}`, title: test.fullName, source: module.name,
      status: test.status === "passed" ? "passed" : test.status === "failed" ? "failed" : "skipped",
      expectedSkipped: test.status !== "passed" && test.status !== "failed",
      durationMs: Math.max(0, Math.round(test.duration ?? 0)), attempt: 1,
      message: test.failureMessages?.join("\n"),
    })));
  return { cases, complete: true, success: report.success,
    message: report.testResults.filter(module => module.message).map(module => module.message).join("\n") || undefined };
}
