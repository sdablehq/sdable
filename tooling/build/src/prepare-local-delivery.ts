import { existsSync } from "node:fs";
import { createHash } from "node:crypto";
import { mkdir, readFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { publishBytes } from "@sdable/node-operations/publication";
import { appendHandlingError } from "@sdable/node-operations/error-diagnostics";
import { withBuildOwner } from "./build-cache.ts";
import { resolveApplicationBuildContext, type ApplicationBuildContext } from "./application-build-context.ts";
import { prepareLocalComponents, type LocalComponentInputs } from "./prepare-local-delivery-materials.ts";
import { prepareLocalRegistry, type LocalRegistryPreparationOptions } from "./prepare-local-delivery-registry.ts";
import { runLocalRegistry } from "./prepare-local-delivery-services.ts";

export class LocalDeliveryPreparationError extends Error {
  readonly code = "local_delivery_preparation_failed";
  readonly data: { readonly stage: string; readonly environment: "test" };
  constructor(stage: string, cause: unknown) {
    super(`Local delivery preparation failed at ${stage}; repair the declared material or service and retry`, { cause });
    this.name = "LocalDeliveryPreparationError";
    this.data = { stage, environment: "test" };
  }
}

export interface LocalDeliveryPreparationOptions extends LocalComponentInputs, LocalRegistryPreparationOptions {
  readonly repositoryRoot: string;
  readonly context: ApplicationBuildContext;
}

export async function prepareLocalDelivery(options: LocalDeliveryPreparationOptions): Promise<{ readonly reportFile: string }> {
  const root = resolve(options.repositoryRoot);
  const { context } = options;
  if (context.environment !== "test") throw new Error("Local delivery preparation only accepts test configuration");
  if (context.configuration.updater.enabled) throw new Error("Enabled updater preparation requires a separately signed and verified App candidate; ordinary component preparation cannot supply it");
  const workRoot = join(root, ".runtime/local-delivery");
  const reportFile = join(workRoot, "preparation.json");
  await mkdir(workRoot, { recursive: true });
  return withBuildOwner(join(root, ".runtime/.local-delivery-preparation"), async () => {
    let stage = "components";
    function report(status: "preparing" | "failed" | "complete") {
      publishBytes(reportFile, JSON.stringify({ schemaVersion: 1, environment: "test", inputDigest: context.inputDigest,
        status, stage, upstreamPreparationAllowed: Boolean(options.allowUpstream),
        verification: "Preparation only; native install, real Agent and release are separate evidence",
      }, null, 2) + "\n", { mode: existsSync(reportFile) ? "replace" : "createNew" });
    }
    report("preparing");
    try {
      const components = await prepareLocalComponents(root, context, options);
      stage = "registry";
      report("preparing");
      const catalogs = await prepareLocalRegistry(root, context, join(workRoot, "preparation", context.inputDigest), options);
      stage = "publication";
      report("preparing");
      for (const file of components.archives) {
        const bytes = await readFile(file.source);
        if (bytes.length !== file.sizeBytes || createHash("sha256").update(bytes).digest("hex") !== file.sha256) {
          throw new Error("Component archive changed after preparation validation");
        }
        await mkdir(dirname(file.destination), { recursive: true });
        publishBytes(file.destination, bytes, { mode: existsSync(file.destination) ? "replace" : "createNew" });
      }
      for (const catalog of [...components.catalogs, ...catalogs]) {
        await mkdir(dirname(catalog.destination), { recursive: true });
        publishBytes(catalog.destination, `${JSON.stringify(catalog.value, null, 2)}\n`, { mode: existsSync(catalog.destination) ? "replace" : "createNew" });
      }
      stage = "complete";
      report("complete");
      return { reportFile };
    } catch (error) {
      const failure = new LocalDeliveryPreparationError(stage, error);
      try { report("failed"); } catch (secondary) { throw appendHandlingError(failure, secondary); }
      throw failure;
    }
  });
}

async function run(): Promise<void> {
  const repositoryRoot = fileURLToPath(new URL("../../..", import.meta.url));
  const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot, args: process.argv.slice(2) });
  const [operation, ...args] = remainingArgs;
  const options: Record<string, string | boolean> = {};
  for (let index = 0; index < args.length; index++) {
    const arg = args[index]!;
    if (arg === "--allow-upstream") { options[arg] = true; continue; }
    if (!["--tilt-catalog", "--web-catalog", "--tauri-catalog", "--codex-tarball", "--claude-tarball", "--upstream-registry", "--registry-userconfig"].includes(arg) || !args[index + 1] || args[index + 1]!.startsWith("--")) throw new Error("Unknown or missing local preparation argument");
    options[arg] = args[++index]!;
  }
  const { context } = resolved;
  if (context.environment !== "test") throw new Error("Local delivery entry only accepts test configuration");
  if (operation === "prepare") {
    const input = Object.fromEntries(Object.entries(options).map(([name, value]) => [name.slice(2).replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase()), value]));
    const result = await prepareLocalDelivery({ repositoryRoot, context, ...input });
    console.log(`Prepared local signed material and dependency closure: ${result.reportFile}`);
  } else if (operation === "registry" && !args.length) {
    process.exitCode = await runLocalRegistry(repositoryRoot, context);
  } else throw new Error("Usage: prepare-local-delivery.ts prepare [--allow-upstream --upstream-registry HTTPS --registry-userconfig FILE] | registry [--env test]");
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await run();
