import { withBuildOwner } from "../../../tooling/build/src/build-cache.ts";
import { publishBytes } from "@sdable/node-operations/publication";
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";
import { resolveApplicationBuildContext } from "../../../tooling/build/src/application-build-context.ts";

const repositoryRoot = fileURLToPath(new URL("../../..", import.meta.url));
const { resolved, remainingArgs } = await resolveApplicationBuildContext({
  repositoryRoot,
  args: process.argv.slice(2),
});
const [output] = remainingArgs;
if (!output) throw new Error("Usage: node scripts/prepare-app-update-config.ts OUTPUT_JSON [--env test|production]");
await withBuildOwner(resolve(output), () => publishBytes(resolve(output), `${JSON.stringify(resolved.context.tauriConfiguration, null, 2)}\n`, { mode: "createNew" }));
