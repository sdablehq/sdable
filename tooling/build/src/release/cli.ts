import { publishBytes } from "@sdable/node-operations/publication";
import { mkdirSync, readFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { impactFromGit, inspectReleaseFramework, repositoryRoot } from "./framework.ts";
import { git } from "./git.ts";
import { buildContextEnvironment, resolveApplicationBuildContext } from "../application-build-context.ts";
import { connectorCatalogIntegrity, prepareConnectorCatalog, publishConnectorCatalog } from "../connector-catalog.ts";
import { verifyConnectorCompatibility } from "../connector-catalog-compatibility.ts";

export async function runReleaseCommand(args = process.argv.slice(2), root = repositoryRoot): Promise<void> {
  const [command = "check", base, changeId, productList] = args;
  const framework = inspectReleaseFramework(root);
  if (command === "catalog-prepare" || command === "catalog-publish") {
    const { resolved, remainingArgs } = await resolveApplicationBuildContext({ repositoryRoot: root, args: args.slice(1) });
    const [input, flag, path] = remainingArgs;
    const publishing = command === "catalog-publish";
    const validOptions = publishing ? flag === "--archive" && path : flag === undefined || flag === "--output" && path;
    if (!input || remainingArgs.length > 3 || !validOptions) {
      throw new Error(publishing ? "Usage: catalog-publish INPUT.json --env production --archive REVIEWED.tgz" :
        "Usage: catalog-prepare INPUT.json [--env test|production] [--output DIRECTORY]");
    }
    const product = framework.products.get("connector-catalog")!;
    const { configuration, environment } = resolved.context;
    const catalog: unknown = JSON.parse(readFileSync(resolve(root, input), "utf8"));
    const liveEnvironment = buildContextEnvironment(process.env, resolved);
    if (publishing) {
      if (environment !== "production") throw new Error("catalog-publish requires the production Registry");
      await publishConnectorCatalog(root, catalog, product.version, configuration, async (artifacts, config) => {
        await verifyConnectorCompatibility(root, artifacts, config, liveEnvironment);
      }, undefined, resolve(root, path!));
      return;
    }
    const prepared = prepareConnectorCatalog(root, catalog, product.version, configuration);
    try {
      const observations = environment === "production"
        ? await verifyConnectorCompatibility(root, prepared.artifacts, configuration, liveEnvironment) : [];
      const directory = path ? resolve(root, path) : join(root, product.root, ".runtime/dist");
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
    console.log(`Release framework OK: ${framework.products.size} products from workspace manifests and native targets.`);
    return;
  }
  if ((command !== "impact" && command !== "mark" && command !== "release-pr") || !base) {
    throw new Error("Usage: check-release-framework.ts check | impact BASE | mark BASE CHANGE_ID PRODUCT[,PRODUCT...] | release-pr BASE OWNER/REPO TARGET_BRANCH [--dry-run] | catalog-prepare INPUT.json [--env test|production] [--output DIRECTORY] | catalog-publish INPUT.json --env production --archive REVIEWED.tgz");
  }
  if (command === "release-pr") {
    const repository = changeId?.match(/^([A-Za-z0-9_.-]+)\/([A-Za-z0-9_.-]+)$/);
    const dryRun = args[4] === "--dry-run";
    if (!repository || !productList || args.length > 5 || (args[4] && !dryRun)) {
      throw new Error("release-pr needs BASE OWNER/REPO TARGET_BRANCH [--dry-run]");
    }
    const impact = impactFromGit(root, base);
    const deferred = new Set(["preview-web", "preview-tauri"]);
    const held = impact.selectedReleaseSet.filter(id => deferred.has(id));
    impact.selectedReleaseSet = impact.selectedReleaseSet.filter(id => !deferred.has(id));
    if (held.length) console.log(`Deferred for the first App release: ${held.join(", ")}`);
    console.log(`Validation set: ${impact.validationSet.join(", ") || "none"}; selected release set: ${impact.selectedReleaseSet.join(", ") || "none"}`);
    if (impact.unknown.length) throw new Error(`Unknown changed input: ${impact.unknown.join(", ")}`);
    if (!impact.selectedReleaseSet.length) return;
    if (git(root, ["status", "--porcelain=v1", "-z"]).length) {
      throw new Error("release-pr requires committed inputs and release intents in a clean checkout");
    }
    const token = process.env["RELEASE_PLEASE_TOKEN"] ?? process.env["GITHUB_TOKEN"];
    if (!dryRun && !token) throw new Error("release-pr requires RELEASE_PLEASE_TOKEN or GITHUB_TOKEN");
    const { GitHub } = await import("release-please");
    const { runSelectedReleasePlease } = await import("./release-please.ts");
    const github = await GitHub.create({ owner: repository[1]!, repo: repository[2]!, defaultBranch: productList, ...(token ? { token } : {}) });
    const head = await github.mergeCommitIterator(productList, { maxResults: 1 }).next();
    if (head.value?.sha !== git(root, ["rev-parse", "HEAD"]).toString().trim()) {
      throw new Error("release-pr target branch must match the local checkout used to select release intents");
    }
    const result = await runSelectedReleasePlease(framework, impact, github, productList, dryRun);
    console.log(JSON.stringify({ dryRun, candidates: result.candidates.map(candidate => ({
      title: candidate.title.toString(), version: candidate.version?.toString(),
      updates: candidate.updates.map(update => update.path),
    })), pullRequests: result.pullRequests.map(pr => pr.number) }, null, 2));
    return;
  }
  if (command === "mark") {
    if (!/^[a-z0-9][a-z0-9-]{1,79}$/.test(changeId ?? "") || !productList) {
      throw new Error("mark needs a change slug and explicit comma-separated products");
    }
    const selected = new Set(productList.split(","));
    if (selected.size !== productList.split(",").length || [...selected].some(id => !framework.products.has(id))) {
      throw new Error(`Invalid release product selection: ${productList}`);
    }
    const impact = impactFromGit(root, base);
    if (impact.unknown.length) throw new Error(`Unknown changed input: ${impact.unknown.join(", ")}`);
    for (const id of selected) {
      const product = framework.products.get(id)!;
      const path = join(root, product.root, "changes", `${changeId}.json`);
      mkdirSync(join(root, product.root, "changes"), { recursive: true });
      publishBytes(path, JSON.stringify({ schemaVersion: 1, change: changeId, unit: id }, null, 2) + "\n", { mode: "createNew" });
      console.log(`Created ${product.root}/changes/${changeId}.json`);
    }
  }
  const impact = impactFromGit(root, base);
  console.log(`Validation set: ${impact.validationSet.join(", ") || "none"}; selected release set: ${impact.selectedReleaseSet.join(", ") || "none"}`);
  if (impact.unknown.length) throw new Error(`Unknown changed input: ${impact.unknown.join(", ")}`);
}
