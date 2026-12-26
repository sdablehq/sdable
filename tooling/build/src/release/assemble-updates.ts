import { withoutUpdaterCredentials } from "../update-environment.ts";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { desktopTarget } from "../desktop-target.ts";
import { verifyWindowsInstaller } from "../windows-release.ts";
import { withBuildOwner } from "../build-cache.ts";
import { verifySource, readUpdateSet, updateName } from "./update-assets.ts";
import { sha256Hex } from "./app-release.ts";

const root = fileURLToPath(new URL("../../../../", import.meta.url));
const win = desktopTarget("win32", "x64").updater;
const mac = desktopTarget("darwin", "arm64").updater;
const bundle = join(root, "target/release/bundle");
const trusted = () => readFileSync(join(root, "config/app-updater-v1.pub"), "utf8");

export function assembleCandidates(input: {
  macDirectory: string; windowsDirectory: string; destination: string;
  version: string; commit: string; publicKey: string;
}) {
  const { macDirectory, windowsDirectory, destination, version, commit, publicKey } = input;
  if (existsSync(destination)) throw new Error("Choose a fresh update destination");
  if (!/^[a-f0-9]{40}$/.test(commit)) throw new Error("Invalid candidate commit");
  const darwin = readUpdateSet(macDirectory, version, [mac], publicKey);
  const windows = readUpdateSet(windowsDirectory, version, [win], publicKey);
  const proofs = [
    ...verifySource(macDirectory, mac, version, commit, darwin.assets[0]!.sha256, publicKey),
    ...verifySource(windowsDirectory, win, version, commit, windows.assets[0]!.sha256, publicKey),
  ];
  if (darwin.metadata.notes !== windows.metadata.notes) throw new Error("Candidate release notes differ");
  const staging = mkdtempSync(destination + ".staging-");
  try {
    for (const file of [...darwin.assets, ...windows.assets, ...proofs]) writeFileSync(join(staging, file.assetName), file.content, { flag: "wx" });
    const manifest = { ...darwin.metadata, platforms: { ...darwin.platforms, ...windows.platforms } };
    writeFileSync(join(staging, "latest.json"), JSON.stringify(manifest, null, 2) + "\n", { flag: "wx" });
    renameSync(staging, destination);
  } finally {
    rmSync(staging, { recursive: true, force: true });
  }
}

async function run() {
  const [operation, apple, windows] = process.argv.slice(2);
  const version = readFileSync(join(root, "apps/desktop/version.txt"), "utf8").trim();
  const env = withoutUpdaterCredentials();
  const git = (...args: string[]) => execFileSync("git", args, { cwd: root, env, encoding: "utf8" }).trim();
  const commit = git("rev-parse", "HEAD");
  if (git("status", "--porcelain", "--untracked-files=no")) throw new Error("Expected a clean release checkout");
  const destination = join(bundle, "updater");
  if (operation === "merge" && apple && windows) {
    mkdirSync(bundle, { recursive: true });
    return withBuildOwner(destination, () => assembleCandidates({
      macDirectory: resolve(apple), windowsDirectory: resolve(windows), destination, version, commit, publicKey: trusted(),
    }));
  }
  if (operation !== "windows" || apple || desktopTarget().updater !== win) {
    throw new Error("Expected windows on the native host or merge MAC_DIRECTORY WINDOWS_DIRECTORY");
  }
  const name = updateName(version, win);
  const installer = join(bundle, "nsis", name);
  const output = join(bundle, "windows-update");
  if (existsSync(output) || existsSync(installer) || env.CARGO_TARGET_DIR || env.CARGO_BUILD_TARGET) {
    throw new Error("Choose a fresh Windows build directory with the default native target");
  }
  execFileSync(process.execPath, ["tooling/build/src/application-build-context.ts", "--env", "production",
    "run", process.execPath, "apps/desktop/scripts/package-tauri.ts", "app"], {
    cwd: root, env: { ...env, SDABLE_RELEASE_NOTICES: "1" }, stdio: "inherit",
  });
  if (git("rev-parse", "HEAD") !== commit || git("status", "--porcelain", "--untracked-files=no")) {
    throw new Error("Release checkout changed during build");
  }
  const staging = mkdtempSync(output + ".staging-");
  try {
    const copy = join(staging, name);
    writeFileSync(copy, readFileSync(installer), { flag: "wx" });
    verifyWindowsInstaller(copy, version);
    const receipt = join(staging, win + ".source.txt");
    const digest = sha256Hex(readFileSync(copy));
    writeFileSync(receipt, commit + "\n" + digest + "\n", { flag: "wx" });
    for (const path of [copy, receipt]) {
      execFileSync(process.execPath, [join(root, "apps/desktop/node_modules/@tauri-apps/cli/tauri.js"),
        "signer", "sign", "--app-version", version, "-p", "", path], { cwd: root, stdio: "ignore" });
    }
    execFileSync(process.execPath, ["apps/desktop/scripts/prepare-app-update-manifest.ts", "--env", "production",
      version, join(staging, "latest.json"), win + "=" + copy], { cwd: root, env, stdio: "inherit" });
    readUpdateSet(staging, version, [win], trusted());
    verifySource(staging, win, version, commit, digest, trusted());
    renameSync(staging, output);
  } finally {
    rmSync(staging, { recursive: true, force: true });
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await run();
