import { existsSync, readFileSync, readdirSync } from "node:fs";
import path from "node:path";

export function inspectProductionArtifacts(directory: string) {
  const issues: string[] = [];
  const visit = (current: string): void => {
    for (const entry of readdirSync(current, { withFileTypes: true })) {
      const file = path.join(current, entry.name);
      if (entry.isSymbolicLink()) { issues.push(`${file}: formal artifact must not link mutable test engineering`); continue; }
      if (entry.isDirectory()) { if (["quality", "playwright-report", "allure-results"].includes(entry.name)) issues.push(`${file}: test engineering in formal artifact`); visit(file); }
      else if (/\.(?:js|mjs|cjs|html|json)$/.test(entry.name) && /__wdio_|plugin:wdio\||quality-desktop-automation|SDABLE_CASE_EVENTS|SDABLE_WORKBENCH_PORT/.test(readFileSync(file, "utf8"))) issues.push(`${file}: test runtime marker in formal artifact`);
    }
  };
  if (!existsSync(directory)) throw new Error(`Production artifact directory is missing: ${directory}`);
  visit(directory);
  return issues;
}

export function inspectNativeExecutable(file: string) {
  if (!existsSync(file)) throw new Error(`Native artifact is missing: ${file}`);
  const bytes = readFileSync(file);
  return ["SDABLE_NATIVE_ACCEPTANCE_NODE", "Host-owned Cua native acceptance started", "quality-automation-permissions", "__wdio_invoke", "plugin:wdio|execute"]
    .filter(marker => bytes.includes(Buffer.from(marker)))
    .map(marker => `${file}: test-only marker in formal native artifact: ${marker}`);
}
