import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { repositoryRoot } from "./config/test-paths.ts";
import { checkSpecVersionFree as inspect } from "../tooling/build/src/release/spec-versions.ts";

export function checkSpecVersionFree(root = repositoryRoot) {
  return inspect(root);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const result = checkSpecVersionFree();
  for (const failure of result.failures) console.error(failure.message);
  if (result.ok) console.log(`Current Spec version-free: ${result.files} 个文件`);
  else process.exitCode = 1;
}
