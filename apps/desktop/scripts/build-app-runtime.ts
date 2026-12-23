import { fileURLToPath } from "node:url";
import { join } from "node:path";

const productRoot = fileURLToPath(new URL("..", import.meta.url));
const repositoryRoot = fileURLToPath(new URL("../../..", import.meta.url));
import { timeBuildStep } from "../../../tooling/build/src/build-step-timing.ts";
import { stageOpenSpec } from "./stage-openspec.ts";
import { stageThirdPartyNotices } from "../../../tooling/build/src/stage-third-party-notices.ts";
import { stageGitRuntimeForApplication } from "../../../tooling/build/src/stage-git-runtime.ts";
import { readGitDistribution } from "../../../tooling/build/src/git-runtime.ts";
import { buildApplicationRuntimeSidecars } from "./application-runtime-sidecars.ts";
import { stageCursorSdk } from "./stage-cursor-sdk.ts";

await timeBuildStep("tool types", () => import("./generate-tool-types.ts"));
await timeBuildStep("OpenSpec", () => stageOpenSpec());

const git = await timeBuildStep("Git runtime", () =>
  stageGitRuntimeForApplication(repositoryRoot, productRoot));
const gitDistribution = readGitDistribution(repositoryRoot);

await timeBuildStep("MCP Host", () => buildApplicationRuntimeSidecars(productRoot));
await timeBuildStep("Cursor SDK", () => stageCursorSdk());

const notices = await timeBuildStep("third-party notices", () => stageThirdPartyNotices({
  strict: process.env.SDABLE_PACKAGE_TAURI_STRICT_NOTICES === "1",
  productManifest: join(productRoot, "package.json"),
  repositoryRoot,
  output: join(productRoot, ".runtime/notices"),
  npmManifests: [join(productRoot, ".runtime/openspec/package/package.json")],
  cargoTargets: [{ manifest: join(productRoot, "host/Cargo.toml") }],
  additionalRecords: [{
    kind: "binary",
    name: "git",
    version: git.version,
    license: gitDistribution.license,
    texts: gitDistribution.licenseTexts.map(text => `git/${text.path}`),
    sources: [
      { url: gitDistribution.source, basis: "Corresponding source for the bundled Git release" },
      { url: gitDistribution.packagingSource, basis: "Relocatable packaging build selected for delivery" },
    ],
  }],
  supplementalAssets: [{
    source: join(productRoot, "resources/third-party"),
    destination: "third-party",
  }, {
    source: join(repositoryRoot, "third-party/git/texts"),
    destination: "git",
  }],
}));
const { strictFailed, ...noticeSummary } = notices;
console.log(JSON.stringify(noticeSummary));
if (strictFailed) {
  console.error("Release third-party notices are incomplete; Tauri build is blocked.");
  process.exitCode = 2;
}
