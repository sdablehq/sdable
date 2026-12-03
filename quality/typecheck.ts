import { resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { repositoryRoot } from "./config/test-paths.ts";
import { generateContractTypes } from "./contracts/generate-types.ts";
import { generateDiagnosticTypes } from "../tooling/build/src/generate-diagnostic-types.ts";

await generateDiagnosticTypes(repositoryRoot, true);
await generateContractTypes(repositoryRoot, true);
for (const [cwd, ...args] of [
  [repositoryRoot, "quality/comment-policy.ts"],
  [repositoryRoot, "apps/desktop/scripts/generate-tool-types.ts"],
  [resolve(repositoryRoot, "quality"), "--run", "lint"],
  [repositoryRoot, "node_modules/typescript/bin/tsc", "-b", "quality/tsconfig.json", "--pretty", "false"],
]) {
  const result = spawnSync(process.execPath, args, { cwd, stdio: "inherit" });
  if (result.error) throw result.error;
  if (result.status !== 0) process.exit(result.status ?? 1);
}
