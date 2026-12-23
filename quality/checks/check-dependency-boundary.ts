import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { scopes } from "../config/dependency-scopes.ts";
import { core, host, within } from "./dependency-policy.ts";
import { rustBoundary } from "./rust-boundary.ts";
import { typescriptBoundary } from "./typescript-boundary.ts";

export function repositoryFiles(root: string) {
  const output = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "-z"], {
    cwd: root, encoding: "utf8", maxBuffer: 16 * 1024 * 1024,
  });
  return [...new Set(output.split("\0").filter(Boolean))].filter(file => existsSync(path.join(root, file)));
}

export function invalidDeclarations(registry: typeof scopes) {
  const issues: string[] = [];
  for (const [source, [layer, ...dependencies]] of Object.entries(registry)) {
    const fromCore = source === core || within(source, "core");
    for (const target of dependencies) {
      const toHost = target === host || within(target, "host");
      if (!Object.hasOwn(registry, target) || layer < registry[target]![0] || (fromCore && toHost)) {
        issues.push(`quality/config/dependency-scopes.ts: invalid declaration ${source} -> ${target}`);
      }
    }
  }
  return issues;
}

export function inspectDependencyBoundary(root = process.cwd(), files = repositoryFiles(root)) {
  const issues = invalidDeclarations(scopes);
  return [...issues, ...rustBoundary(root, files), ...typescriptBoundary(root, files)].sort();
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const issues = inspectDependencyBoundary();
  if (issues.length) {
    console.error(issues.join("\n"));
    process.exitCode = 1;
  } else console.log("Dependency boundaries OK");
}
