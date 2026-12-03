import { fileURLToPath } from "node:url";
import { join } from "node:path";

const productRoot = fileURLToPath(new URL("..", import.meta.url));
const repositoryRoot = fileURLToPath(new URL("../../..", import.meta.url));
import { timeBuildStep } from "../../../tooling/build/src/build-step-timing.ts";
import { stageOpenSpec } from "./stage-openspec.ts";
import { stageThirdPartyNotices } from "../../../tooling/build/src/stage-third-party-notices.ts";
import { buildApplicationRuntimeSidecars } from "./application-runtime-sidecars.ts";

await timeBuildStep("tool types", () => import("./generate-tool-types.ts"));
await timeBuildStep("OpenSpec", () => stageOpenSpec());

await timeBuildStep("MCP Host", () => buildApplicationRuntimeSidecars(productRoot));

const notices = await timeBuildStep("third-party notices", () => stageThirdPartyNotices({
  strict: process.env.SDABLE_PACKAGE_TAURI_STRICT_NOTICES === "1",
  productManifest: join(productRoot, "package.json"),
  repositoryRoot,
  output: join(productRoot, ".runtime/notices"),
  npmManifests: [join(productRoot, ".runtime/openspec/package/package.json")],
  cargoTargets: [{ manifest: join(productRoot, "host/Cargo.toml") }],
  supplementalAssets: [{
    source: join(productRoot, "resources/third-party"),
    destination: "third-party",
  }],
}));
const { strictFailed, ...noticeSummary } = notices;
console.log(JSON.stringify(noticeSummary));
if (strictFailed) {
  console.error("Release third-party notices are incomplete; Tauri build is blocked.");
  process.exitCode = 2;
}
