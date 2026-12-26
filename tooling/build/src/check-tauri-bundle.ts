import { excludeEmbeddedComponents } from "./component-materials.ts";
import { inspectNativeExecutable, inspectProductionArtifacts } from "./artifact-isolation.ts";
import { verifyApplicationStorage } from "./storage-distribution.ts";
import { inspectManagedOpenSpecRuntime } from "./openspec-runtime.ts";
import { inspectPackagedSdableGovernance } from "./openspec-governance.ts";
import { inspectGitRuntime, readGitDistribution, verifyCodeSignature } from "./git-runtime.ts";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repositoryRoot = fileURLToPath(new URL("../../..", import.meta.url));

export async function checkTauriBundle(bundlePath: string) {
const resources = path.join(bundlePath, "Contents", "Resources");
const requiredFiles = [
  "third-party-notices/index.json",
  "openspec/openspec-bundle.json",
  "openspec/package/package.json",
  "sdable-mcp-host.mjs", "sdable-acp-bridge.mjs", "sdable-cursor-sdk.mjs",
  "cursor-sdk/manifest.json",
  "git/bin/git",
  "git/libexec/git-core/git",
  "git/share/git-core/templates/description",
];

if (!fs.existsSync(path.join(bundlePath, "Contents", "MacOS", "sdable-desktop"))) {
  throw new Error(`bundle executable is missing: ${bundlePath}`);
}

for (const relativePath of requiredFiles) {
  const absolutePath = path.join(resources, relativePath);
  if (!fs.existsSync(absolutePath)) {
    throw new Error(`required bundle resource is missing: ${absolutePath}`);
  }
}

inspectManagedOpenSpecRuntime(path.join(resources, "openspec"));
inspectPackagedSdableGovernance(path.join(resources, "openspec/package/schemas"));

const gitDistribution = readGitDistribution(repositoryRoot);
await inspectGitRuntime(path.join(resources, gitDistribution.directory), {
  distribution: gitDistribution,
  verifySignatures: true,
  verifyMaterialDigest: false,
});
inspectGitNotice(path.join(resources, "third-party-notices/index.json"), gitDistribution);
verifyCodeSignature(bundlePath);

for (const forbidden of ["acp", "codex-connector", "deepseek", "tilt"]) {
  if (fs.existsSync(path.join(resources, forbidden))) {
    throw new Error(`Agent runtime resources must not be bundled: ${forbidden}`);
  }
}

excludeEmbeddedComponents(fs.readdirSync(resources, { recursive: true, encoding: "utf8" }));
for (const forbidden of ["preview-host", "preview-capture", "preview-tauri"]) {
  if (fs.existsSync(path.join(resources, forbidden))) {
    throw new Error(`Preview runtime resources must be downloaded independently: ${forbidden}`);
  }
}

const bundledNodeBinary = [
  path.join(resources, "node/bin/node"),
  path.join(resources, "node/bin/node.exe"),
  path.join(resources, "node/node.exe"),
].find((candidate) => fs.existsSync(candidate));
if (bundledNodeBinary) {
  throw new Error(`Node runtime must not be bundled in the installer: ${bundledNodeBinary}`);
}

const testLeaks = inspectNativeExecutable(path.join(bundlePath, "Contents", "MacOS", "sdable-desktop"));
if (testLeaks.length) throw new Error(testLeaks.join("\n"));

const compatibility = verifyApplicationStorage(path.join(bundlePath, "Contents", "MacOS", "sdable-desktop"));
return compatibility;

}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const issues = inspectProductionArtifacts("apps/desktop/dist");
  if (issues.length) throw new Error(issues.join("\n"));
  const bundle = path.resolve(process.argv[2] ?? path.join(process.env.CARGO_TARGET_DIR ?? "target", "release/bundle/macos/Sdable.app"));
  await checkTauriBundle(bundle);
  console.log(`Tauri bundle OK: ${bundle}`);
}

function inspectGitNotice(indexPath: string, distribution: ReturnType<typeof readGitDistribution>) {
  const index = JSON.parse(fs.readFileSync(indexPath, "utf8")) as {
    packages?: Array<{ kind?: string; name?: string; version?: string; texts?: string[] }>;
  };
  const record = index.packages?.find(item => item.kind === "binary" && item.name === "git");
  if (!record || record.version !== distribution.version || !record.texts?.length) {
    throw new Error(`Third-party notices do not record the bundled Git ${distribution.version}`);
  }
  for (const text of distribution.licenseTexts) {
    const relativePath = `git/${text.path}`;
    if (!record.texts.includes(relativePath) || !fs.existsSync(path.join(path.dirname(indexPath), relativePath))) {
      throw new Error(`Third-party notices are missing the Git license text ${relativePath}`);
    }
  }
}
