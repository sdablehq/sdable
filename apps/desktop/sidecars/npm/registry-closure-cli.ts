import { readFileSync } from "node:fs";
import { isAbsolute } from "node:path";
import { executeRegistryOperation, RegistryOperationError } from "@sdable/node-operations/registry/registry-operation";

try {
  if (process.argv.length > 3 || (process.argv[2] !== undefined && !isAbsolute(process.argv[2]))) {
    throw new RegistryOperationError("Registry operation requires one private input file or stdin JSON");
  }
  let input: unknown;
  try { input = JSON.parse(readFileSync(process.argv[2] ?? 0, "utf8")); }
  catch { throw new RegistryOperationError("Registry operation input is unreadable"); }
  console.log(JSON.stringify(await executeRegistryOperation(input)));
} catch (error) {
  console.log(JSON.stringify({ status: "failed", code: "connector_registry_metadata_invalid",
    message: error instanceof RegistryOperationError ? error.message
      : error instanceof Error ? `Registry operation failed: ${error.message}` : "Registry operation failed" }));
  process.exitCode = 1;
}
