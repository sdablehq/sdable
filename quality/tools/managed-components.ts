import { stageTilt } from "../../third-party/tilt/scripts/stage-tilt.ts";
import { generateKeyPairSync } from "node:crypto";
import { pathToFileURL } from "node:url";
import { stageDataAsset } from "../../tooling/build/src/stage-data-asset.ts";
import { stageCuaAsset } from "../../tooling/build/src/stage-cua-asset.ts";
import { spawnSync } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { stagePreviewTauriRuntime } from "../../previews/tauri/scripts/composition.ts";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { stageCuaDriver } from "../../tooling/build/src/stage-cua-driver.ts";
import { buildWriterLock } from "../../tooling/build/src/writer-lock-helper.ts";

// Verify platform archives and optional shared speech weights as data. Only install into a temporary Host root.
const root = process.cwd();
process.env.SDABLE_BUNDLE_WRITER_LOCK ??= buildWriterLock(root);
const staging = await mkdtemp(join(tmpdir(), "sdable-managed-components-"));
try {
  for (const [platform, variable, extension] of [
    ["darwin-arm64", "SDABLE_TEST_CUA_MAC", "tar.gz"],
    ["win32-x64", "SDABLE_TEST_CUA_WINDOWS", "zip"],
  ] as const) {
    const destination = join(staging, platform);
    await stageCuaDriver({ destination, platform });
    const pin = JSON.parse(await readFile(join(destination, "cua-distribution.json"), "utf8"));
    process.env[variable] = join(root, ".runtime/cache/cua", pin.archiveSha256 + "." + extension);
  }
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const catalog = pathToFileURL(join(staging, "catalog.json"));
  await stageCuaAsset({ root, key: privateKey, platform: process.platform + "-" + process.arch,
    output: staging, catalogName: "catalog.json", artifactBaseUrl: new URL(".", catalog).href });
  process.env.SDABLE_TEST_COMPONENT_PUBLIC_KEY = publicKey.export({ type: "spki", format: "der" }).subarray(-32).toString("base64");
  process.env.SDABLE_TEST_CUA_CATALOG = catalog.href;
  const tiltCatalog = pathToFileURL(join(staging, "tilt-catalog.json"));
  await stageTilt({ output: staging, catalogName: "tilt-catalog.json", signingKey: privateKey,
    trustedPublicKeyContent: process.env.SDABLE_TEST_COMPONENT_PUBLIC_KEY,
    artifactBaseUrl: new URL(".", tiltCatalog).href });
  process.env.SDABLE_TEST_TILT_CATALOG = tiltCatalog.href;
  const tests = [
    "pinned_archives_extract_verify_and_detect_replacement",
    "install_once_reuse_offline_share_across_sessions_and_remove",
    "never_accept_a_bundle_driver_or_remove_a_leased_version",
  ].map(name => "base_component::cua::tests::" + name);
  if (process.env.SDABLE_TEST_CUA_PIPE === "1") {
    if (process.platform !== "win32") throw new Error("Windows pipe acceptance requires a Windows host");
    await stagePreviewTauriRuntime(join(staging, "bundle"), { sourceRoot: root });
    process.env.SDABLE_TEST_NODE = process.execPath;
    process.env.SDABLE_TEST_CUA_BUNDLE = join(staging, "bundle");
    tests.unshift("base_component::cua::tests::installed_driver_private_pipe_and_shutdown");
  }
  tests.push("base_component::tests::staged_tilt_catalog_round_trip");
  tests.push("base_component::tests::replaced_component_stage_is_neither_published_nor_removed");
  if (process.env.SDABLE_TEST_KATA_ARCHIVE) {
    if (process.platform !== "darwin" || process.arch !== "arm64") throw new Error("Kata requires macOS arm64");
    const catalog = join(staging, "kata-catalog.json");
    await stageDataAsset({ id: "kata", root, catalog, key: privateKey, material: process.env.SDABLE_TEST_KATA_ARCHIVE, environment: "test" });
    process.env.SDABLE_TEST_KATA_CATALOG = pathToFileURL(catalog).href;
    tests.push("base_component::kata::tests::signed_kernel_install_legacy_migration_lease_and_corruption");
  }
  if (process.env.SDABLE_TEST_SPEECH_MODEL) {
    const catalog = join(staging, "speech-catalog.json");
    await stageDataAsset({ id: "speech", root, catalog, key: privateKey, material: process.env.SDABLE_TEST_SPEECH_MODEL, environment: "test" });
    process.env.SDABLE_TEST_SPEECH_CATALOG = pathToFileURL(catalog).href;
    tests.push("base_component::speech::tests::signed_model_install_and_offline_import_respect_publication_boundary");
  }
  const result = spawnSync(process.execPath, [
    "tooling/build/src/application-build-context.ts", "--env", "test", "run",
    "cargo", "test", "--locked", "-p", "sdable-desktop", "--lib", "--",
    "--include-ignored", "--test-threads=1", "--exact", "--color", "never", ...tests,
  ], { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], windowsHide: true });
  if (result.error) throw result.error;
  console.log(result.stdout);
  if (result.status !== 0 || tests.some(name => !result.stdout.includes("test " + name + " ... ok"))) {
    throw new Error("Managed component lifecycle tests did not all pass");
  }
} finally {
  await rm(staging, { recursive: true, force: true });
}
