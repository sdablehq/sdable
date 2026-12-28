import { execFileSync } from "node:child_process";
import { join } from "node:path";
import type { GitDistribution } from "./git-runtime.ts";

function components(version: string) {
  if (!/^\d+\.\d+(?:\.\d+)?$/.test(version)) throw new Error("Invalid macOS version " + version);
  return version.split(".").map(Number);
}

export function checkDeploymentTarget(binary: string, version: string, minimum: string, main = false) {
  const actual = components(version);
  const floor = components(minimum);
  for (let i = 0; i < 3; i++) {
    const difference = (actual[i] ?? 0) - (floor[i] ?? 0);
    if (!difference) continue;
    if (!main && difference < 0) return;
    throw new Error(binary + " targets macOS " + version + ", bundle minimum is " + minimum);
  }
}

// Launch Services checks the plist, while dyld checks each executable independently.
export function inspectMacOSDeployment(contents: string, distribution: GitDistribution) {
  const plist = (key: string) =>
    execFileSync("/usr/bin/plutil", ["-extract", key, "raw", "-o", "-", join(contents, "Info.plist")],
      { encoding: "utf8" }).trim();
  const minimum = distribution.minimumMacOS;
  checkDeploymentTarget("Info.plist", plist("LSMinimumSystemVersion"), minimum, true);
  const git = join(contents, "Resources", distribution.directory);
  const main = join(contents, "MacOS", plist("CFBundleExecutable"));
  if (!distribution.lfs) throw new Error("Missing Git LFS distribution");
  for (const binary of [main, join(git, distribution.entry), join(git, distribution.lfs.entry)]) {
    const build = execFileSync("/usr/bin/xcrun", ["vtool", "-arch", "arm64", "-show-build", binary],
      { encoding: "utf8" });
    const version = build.match(/\bminos\s+([0-9.]+)/)?.[1];
    if (!version) throw new Error("Missing deployment target for " + binary);
    checkDeploymentTarget(binary, version, minimum, binary === main);
  }
}
