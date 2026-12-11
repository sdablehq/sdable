import { inspectProductionArtifacts, inspectNativeExecutable } from "../../tooling/build/src/artifact-isolation.ts";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import { inspectRustTestBoundary } from "./rust-test-boundary.ts";
import { inspectProviderOwnership } from "./provider-ownership.ts";
import { isJsTestFile } from "../tools/test-source-paths.ts";


export function inspectQualityBoundary(root = process.cwd()) {
  const listed = spawnSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"], { cwd: root, encoding: "utf8" });
  if (listed.status !== 0) throw new Error("Cannot inspect repository test boundary");
  const files = [...new Set(listed.stdout.split("\0").filter(Boolean))].filter(file => existsSync(path.join(root, file)));
  const issues: string[] = [];
  const rust = inspectRustTestBoundary(root, files);
  issues.push(...rust.issues);
  issues.push(...inspectProviderOwnership(root, files).issues);
  for (const file of files) {
    if (file.startsWith("quality/") || file.startsWith("third-party/")) continue;
    if (/^(test-results|playwright-report)\//.test(file)) {
      issues.push(`${file}: test reports belong in quality/`);
    }
    if (!/\.(?:[cm]?[jt]sx?|rs)$/.test(file)) continue;
    if (isJsTestFile(file) || rust.testFiles.has(file)) continue;
    const source = readFileSync(path.join(root, file), "utf8");
    const references = [...source.matchAll(/(?:\bfrom\s*|\bimport\s*(?:\(\s*)?|\brequire\s*\(\s*|include(?:_str)?!\s*\(|#\[path\s*=\s*)["']([^"']+)["']/g)];
    for (const reference of references) {
      const specifier = reference[1]!;
      if (/^(?:\.{1,2}\/|\/)/.test(specifier)
        && (isJsTestFile(specifier) || isJsTestFile(`${specifier}.ts`))) {
        issues.push(`${file}: production dependency on a unit test file`);
      }
      if (!reference[1]!.includes("quality/")) continue;
      const isTestPath = reference[0].startsWith("#[path")
        && rust.allowedQualityPaths.get(file)?.has(reference[1]!);
      if (!isTestPath) {
        issues.push(`${file}: product dependency on quality/ is not an allowed assembly point`);
      }
    }
  }
  const capabilities = JSON.parse(readFileSync(path.join(root, "apps/desktop/host/capabilities/default.json"), "utf8"));
  if (capabilities.permissions.some((permission: unknown) => typeof permission === "string" && permission.startsWith("wdio"))) issues.push("formal default capability contains test-only WebDriver permissions");
  return { files: files.length, issues };
}

export { inspectProductionArtifacts, inspectNativeExecutable } from "../../tooling/build/src/artifact-isolation.ts";

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const mode = process.argv[2];
  const issues = mode === "--dist"
    ? inspectProductionArtifacts(path.resolve(process.argv[3] ?? "dist"))
    : mode === "--native"
      ? inspectNativeExecutable(path.resolve(process.argv[3] ?? "target/release/sdable-desktop"))
      : inspectQualityBoundary().issues;
  if (issues.length) { console.error(issues.join("\n")); process.exitCode = 1; }
  else console.log(`Quality ${mode === "--dist" || mode === "--native" ? "artifact" : "source"} boundary OK`);
}
