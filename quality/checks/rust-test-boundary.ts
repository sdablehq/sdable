import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { isRustTestFile } from "../tools/test-source-paths.ts";

const isQualityRustTest = (file: string) => file.startsWith("quality/cases/rust/") && file.endsWith(".rs");
const hasFileTestGuard = (source: string) => source.split("\n", 1)[0]!.trim() === "#![cfg(test)]";

export function inspectRustTestBoundary(root: string, files: readonly string[]) {
  const issues = [];
  const testFiles = new Set<string>();
  const allowedQualityPaths = new Map<string, Set<string>>();
  for (const file of files) {
    if (!file.endsWith(".rs") || file.startsWith("third-party/")) continue;
    const localTest = isRustTestFile(file);
    const qualityTest = isQualityRustTest(file);
    const source = readFileSync(path.join(root, file), "utf8");
    if (localTest || qualityTest) {
      testFiles.add(file);
      if (!hasFileTestGuard(source)) issues.push(`${file}: Rust unit test file must begin with #![cfg(test)]`);
    }
    if (file.startsWith("quality/")) continue;
    for (const match of source.matchAll(/#\[\s*path\s*=\s*"([^"]*quality\/cases\/rust\/[^"]+)"\s*\]/g)) {
      const referenced = match[1]!;
      const target = path.join(root, referenced.slice(referenced.indexOf("quality/cases/rust/")));
      if (!existsSync(target)) {
        issues.push(`${file}: quality module target is missing: ${referenced}`);
      } else if (!hasFileTestGuard(readFileSync(target, "utf8"))) {
        issues.push(`${file}: quality module target lacks #![cfg(test)]: ${referenced}`);
      } else {
        const allowed = allowedQualityPaths.get(file) ?? new Set();
        allowed.add(referenced);
        allowedQualityPaths.set(file, allowed);
      }
    }
  }
  return { issues, testFiles, allowedQualityPaths };
}
