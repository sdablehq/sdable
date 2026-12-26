import { spawnSync } from "node:child_process";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { stageCuaDriver } from "../../tooling/build/src/stage-cua-driver.ts";
import { buildWriterLock } from "../../tooling/build/src/writer-lock-helper.ts";

// Verify both distributions as data. Only install into a temporary Host root.
const root = process.cwd();
process.env.SDABLE_BUNDLE_WRITER_LOCK ??= buildWriterLock(root);
const staging = await mkdtemp(join(tmpdir(), "sdable-managed-cua-"));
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
  const tests = [
    "pinned_archives_extract_verify_and_detect_replacement",
    "install_once_reuse_offline_share_across_sessions_and_remove",
    "never_accept_a_bundle_driver_or_remove_a_leased_version",
  ].map(name => "managed_cua::tests::" + name);
  const result = spawnSync(process.execPath, [
    "tooling/build/src/application-build-context.ts", "--env", "test", "run",
    "cargo", "test", "--locked", "-p", "sdable-desktop", "--lib", "--",
    "--include-ignored", "--test-threads=1", "--exact", "--color", "never", ...tests,
  ], { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], windowsHide: true });
  if (result.error) throw result.error;
  console.log(result.stdout);
  if (result.status !== 0 || tests.some(name => !result.stdout.includes("test " + name + " ... ok"))) {
    throw new Error("Managed CUA lifecycle tests did not all pass");
  }
} finally {
  await rm(staging, { recursive: true, force: true });
}
