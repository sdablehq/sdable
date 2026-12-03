import path from "node:path";
import { fileURLToPath } from "node:url";
import { generateSchemaTypes } from "./generate-schema-types.ts";

const root = fileURLToPath(new URL("../../..", import.meta.url));
export function generateDiagnosticTypes(repositoryRoot = root, check = false): Promise<void> {
  return generateSchemaTypes(repositoryRoot, [[
    "packages/node-operations/diagnostic.schema.json",
    "packages/node-operations/src/diagnostic-contract.generated.ts",
  ]], "node tooling/build/src/generate-diagnostic-types.ts", check);
}
if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await generateDiagnosticTypes(root, process.argv.includes("--check"));
}
