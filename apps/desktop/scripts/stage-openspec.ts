import { buildCommand } from "../../../tooling/build/src/package-manager.ts";
import { publishBuildOutput } from "@sdable/node-operations/publication";
import { cp, mkdir, readFile, realpath, rm } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { digestBuildInputs, readJsonIfPresent, writeJsonAtomic, withBuildOwner } from "../../../tooling/build/src/build-cache.ts";
import {
  digestRuntimeTree,
  fileDigest,
  inspectManagedOpenSpecRuntime,
  managedOpenSpecCliEntry,
  managedOpenSpecPackage,
} from "../../../tooling/build/src/openspec-runtime.ts";
import {
  inspectPackagedSdableGovernance,
  inspectSdableGovernanceAsset,
  sdableSchemaName,
} from "../../../tooling/build/src/openspec-governance.ts";

const projectRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");

export async function stageOpenSpec({ root = projectRoot }: { root?: string } = {}): Promise<void> {
return withBuildOwner(join(root, ".runtime/.openspec-stage"), async () => {
const stageRoot = join(root, ".runtime", "openspec");
const lockRoot = join(root, "resources", "openspec");
const governanceRoot = join(root, "resources", "sdable-governance");
const schemaSource = join(governanceRoot, sdableSchemaName);
const governanceAsset = inspectSdableGovernanceAsset(schemaSource);
const packageStage = join(stageRoot, "package");
const schemasStage = join(packageStage, "schemas");
const packageName = managedOpenSpecPackage;
const packageJson = JSON.parse(await readFile(join(lockRoot, "package.json"), "utf8")) as {
  dependencies?: Record<string, string>;
};
const packageLock = JSON.parse(await readFile(join(lockRoot, "package-lock.json"), "utf8")) as {
  packages?: Record<string, { integrity?: string; engines?: { node?: string } }>;
};
const packageVersion = packageJson.dependencies?.[packageName];
if (!packageVersion || !/^\d+\.\d+\.\d+$/.test(packageVersion)) {
  throw new Error(`OpenSpec dependency must be pinned to an exact version: ${packageVersion ?? "missing"}`);
}
const lockedPackage = packageLock.packages?.[`node_modules/${packageName}`];
if (!lockedPackage?.integrity?.startsWith("sha512-") || !lockedPackage.engines?.node) {
  throw new Error("OpenSpec package lock has no integrity or Node requirement");
}
const patchNames = ["proposal-diagnostic.patch", "requirement-markdown.patch"];
const patchPaths = patchNames.map(name => fileURLToPath(new URL(`../resources/openspec/${name}`, import.meta.url)));
const cachePath = join(stageRoot, "stage-cache-v2.json");
const inputDigest = await digestBuildInputs({
  namespace: "sdable-openspec-stage-v2",
  values: [
    ["node", process.version],
    ["platform", process.platform],
    ["arch", process.arch],
  ],
  paths: [
    ...patchPaths,
    { path: join(lockRoot, "package.json"), label: "package.json" },
    { path: join(lockRoot, "package-lock.json"), label: "package-lock.json" },
    { path: governanceRoot, label: "sdable-governance" },
    { path: fileURLToPath(import.meta.url), label: "scripts/stage-openspec.ts" },
    { path: fileURLToPath(new URL("../../../tooling/build/src/build-cache.ts", import.meta.url)), label: "scripts/build-cache.ts" },
    { path: fileURLToPath(new URL("../../../tooling/build/src/openspec-governance.ts", import.meta.url)), label: "scripts/openspec-governance.ts" },
    { path: fileURLToPath(new URL("../../../tooling/build/src/openspec-runtime.ts", import.meta.url)), label: "scripts/openspec-runtime.ts" },
  ],
});
const cached = await readJsonIfPresent<{ inputDigest?: string }>(cachePath, { invalid: "miss" });
if (cached?.inputDigest === inputDigest) {
  try {
    const cachedRuntime = inspectManagedOpenSpecRuntime(stageRoot);
    if (cachedRuntime.package !== packageName ||
        cachedRuntime.version !== packageVersion ||
        cachedRuntime.node !== lockedPackage.engines.node ||
        cachedRuntime.workflowProfile !== "core" ||
        cachedRuntime.integrity !== lockedPackage.integrity ||
        cachedRuntime.cliEntry !== managedOpenSpecCliEntry)
      throw new Error("OpenSpec staging cache content changed");
    inspectPackagedSdableGovernance(schemasStage, governanceAsset);
    validateStagedGovernance(packageStage, sdableSchemaName, root);
    console.log(`OpenSpec staging cache hit for ${packageName}@${packageVersion}.`);
    return;
  } catch {
  }
}

await rm(stageRoot, { recursive: true, force: true });
await mkdir(stageRoot, { recursive: true });
await cp(join(lockRoot, "package.json"), join(stageRoot, "package.json"));
await cp(join(lockRoot, "package-lock.json"), join(stageRoot, "package-lock.json"));

const npm = buildCommand(
  "npm",
  [
    "ci",
    "--prefix",
    await realpath(stageRoot),
    "--omit=dev",
    "--ignore-scripts",
    "--no-audit",
    "--no-fund",
  ],
);
const result = spawnSync(npm.command, npm.args,
  { cwd: root, stdio: "inherit" },
);
if (result.status !== 0) {
  throw new Error("npm install failed with status " + (result.status ?? "unknown"));
}

const installedPackage = join(stageRoot, "node_modules", "@fission-ai", "openspec");
const cliEntry = join(installedPackage, "bin", "openspec.js");
const installedMetadata = JSON.parse(await readFile(join(installedPackage, "package.json"), "utf8")) as {
  name?: string;
  version?: string;
  license?: string;
  engines?: { node?: string };
};
if (installedMetadata.name !== packageName || installedMetadata.version !== packageVersion ||
    installedMetadata.engines?.node !== lockedPackage.engines.node) {
  throw new Error("Installed OpenSpec package differs from the locked dependency");
}
try {
  await readFile(cliEntry);
} catch (error) {
  throw new Error("OpenSpec CLI entry was not staged: " + cliEntry, { cause: error });
}

const patched = spawnSync("git", ["apply", "--no-index", ...patchPaths], {
  cwd: installedPackage, stdio: "inherit",
  env: { ...process.env, GIT_CEILING_DIRECTORIES: dirname(installedPackage) },
});
if (patched.error || patched.status !== 0) throw new Error("Could not apply the OpenSpec runtime patches", { cause: patched.error });
await cp(installedPackage, packageStage, { recursive: true });
await rm(installedPackage, { recursive: true, force: true });
await rm(join(stageRoot, "node_modules", ".bin"), { recursive: true, force: true });
await cp(schemaSource, join(schemasStage, sdableSchemaName), { recursive: true });
inspectPackagedSdableGovernance(schemasStage, governanceAsset);
validateStagedGovernance(packageStage, sdableSchemaName, root);
const packageDigest = fileDigest(join(packageStage, "package.json"));
const cliDigest = fileDigest(join(packageStage, "bin", "openspec.js"));
const runtimeTreeDigest = digestRuntimeTree(packageStage, join(stageRoot, "node_modules"));
publishBuildOutput(
  join(stageRoot, "openspec-bundle.json"),
  JSON.stringify(
    {
      package: packageName,
      version: packageVersion,
      node: installedMetadata.engines.node,
      license: installedMetadata.license ?? "",
      workflowProfile: "core",
      integrity: lockedPackage.integrity,
      packageDigest,
      cliDigest,
      runtimeTreeDigest,
      patches: patchNames,
      cliEntry: managedOpenSpecCliEntry,
    },
    null,
    2,
  ) + "\n", {mode: "createNew"},
);
await writeJsonAtomic(cachePath, { schemaVersion: 1, inputDigest });

console.log(
  "Staged " + packageName + "@" + packageVersion +
  " with " + sdableSchemaName +
  " at " + stageRoot,
);

});
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await stageOpenSpec();

function validateStagedGovernance(packageRoot: string, schemaName: string, cwd: string) {
  const result = spawnSync(
    process.execPath,
    [
      join(packageRoot, "bin", "openspec.js"),
      "schema",
      "validate",
      schemaName,
      "--json",
    ],
    {
      cwd,
      encoding: "utf8",
      env: {
        ...process.env,
        OPENSPEC_TELEMETRY: "0",
        OPENSPEC_NO_UPDATE_CHECK: "1",
        DO_NOT_TRACK: "1",
        NO_COLOR: "1",
      },
    },
  );
  if (result.error) {
    throw new Error(`Could not validate staged schema ${schemaName}`, {
      cause: result.error,
    });
  }
  let output: { valid?: unknown } = {};
  try {
    output = JSON.parse(result.stdout.trim()) as { valid?: unknown };
  } catch (error) {
    throw new Error(
      `Staged schema validation returned invalid JSON: ${result.stdout}; ${result.stderr}`,
      { cause: error },
    );
  }
  if (result.status !== 0 || output.valid !== true) {
    throw new Error(
      `Staged schema ${schemaName} failed validation: ${result.stdout}; ${result.stderr}`,
    );
  }
}
