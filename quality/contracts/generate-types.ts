import path from "node:path";
import { fileURLToPath } from "node:url";
import { repositoryRoot } from "../config/test-paths.ts";
import { generateSchemaTypes } from "../../tooling/build/src/generate-schema-types.ts";

export function generateContractTypes(root = repositoryRoot, check = false): Promise<void> {
  return generateSchemaTypes(root, [
    ["quality/contracts/catalog.schema.json", "quality/catalog/schema.generated.ts"],
    ["quality/maintenance/output.schema.json", "quality/maintenance/output.generated.ts"],
  ], "node quality/contracts/generate-types.ts", check);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await generateContractTypes(repositoryRoot, process.argv.includes("--check"));
}
