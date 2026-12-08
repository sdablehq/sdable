import { publishBytes } from "@sdable/node-operations/publication";
import { mkdirSync, readFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { inspectReleaseFramework, repositoryRoot } from "./framework.ts";
import { buildContextEnvironment, resolveApplicationBuildContext } from "../application-build-context.ts";
import { connectorCatalogIntegrity, prepareConnectorCatalog, publishConnectorCatalog } from "../connector-catalog.ts";
import { verifyConnectorCompatibility } from "../connector-catalog-compatibility.ts";

export async function runReleaseCommand(args = process.argv.slice(2), root = repositoryRoot): Promise<void> {
  const [command = "check", input] = args;
  const framework = inspectReleaseFramework(root);
  if (command === "catalog-prepare" || command === "catalog-publish") {
    const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot: root, args: args.slice(1) });
    const [catalogInput, option, output] = remainingArgs;
    const publishing = command === "catalog-publish";
    const validOptions = publishing ? option === "--archive" && output : option === undefined || option === "--output" && output;
    if (!catalogInput || remainingArgs.length > 3 || !validOptions) {
      throw new Error(publishing ? "Usage: catalog-publish INPUT.json --env production --archive REVIEWED.tgz" :
        "Usage: catalog-prepare INPUT.json [--env test|production] [--output DIRECTORY]");
    }
    const product = framework.products.get("connector-catalog");
    if (!product) throw new Error("Missing connector catalog product");
    const { configuration, environment } = resolved.context;
    const catalog: unknown = JSON.parse(readFileSync(resolve(root, catalogInput), "utf8"));
    const liveEnvironment = buildContextEnvironment(process.env, resolved);
    if (publishing) {
      if (environment !== "production") throw new Error("catalog-publish requires the production Registry");
      if (option !== "--archive" || !output) throw new Error("catalog-publish requires --archive REVIEWED.tgz");
      await publishConnectorCatalog(root, catalog, product.version, configuration, async (artifacts, config) => {
        await verifyConnectorCompatibility(root, artifacts, config, liveEnvironment);
      }, undefined, resolve(root, output));
      return;
    }
    const prepared = prepareConnectorCatalog(root, catalog, product.version, configuration);
    try {
      const observations = environment === "production"
        ? await verifyConnectorCompatibility(root, prepared.artifacts, configuration, liveEnvironment) : [];
      const directory = output ? resolve(root, output) : join(root, product.root, ".runtime/dist");
      const artifact = join(directory, basename(prepared.archive));
      const result = { artifact, integrity: connectorCatalogIntegrity(prepared.archive), package: product.manifest.name,
        version: product.version, environment, compatibility: observations.length ? "passed" : "not-run", observations, published: false };
      mkdirSync(directory, { recursive: true });
      publishBytes(artifact, readFileSync(prepared.archive), { mode: "createNew" });
      console.log(JSON.stringify(result));
    } finally { prepared.cleanup(); }
    return;
  }
  if (command === "check") {
    if (input) throw new Error("check does not accept arguments");
    console.log(`Release framework OK: ${framework.products.size} products from workspace manifests and native targets.`);
    return;
  }
  throw new Error("Usage: check-release-framework.ts check | catalog-prepare INPUT.json [--env test|production] [--output DIRECTORY] | catalog-publish INPUT.json --env production --archive REVIEWED.tgz");
}
