import { withoutUpdaterCredentials } from "../update-environment.ts";
import { execFileSync } from "node:child_process";
import { existsSync, lstatSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { sha256Hex } from "./app-release.ts";
import { ReleaseCandidateError } from "./candidate.ts";
import { desktopTarget } from "../desktop-target.ts";

const mac = desktopTarget("darwin", "arm64").updater;
const windows = desktopTarget("win32", "x64").updater;
type Target = typeof mac | typeof windows;
type Asset = { assetName: string; content: Buffer; sha256: string };
type Entry = { url: string; signature: string };

export function updateName(version: string, target: Target) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new ReleaseCandidateError("invalid_version", version);
  return "Sdable_" + version + (target === windows ? "_x64-setup.exe" : "_aarch64.app.tar.gz");
}

function changed(name: string): never {
  throw new ReleaseCandidateError("material_changed", "Invalid App update material: " + name);
}

function read(directory: string, assetName: string): Asset {
  const path = join(directory, assetName);
  if (!lstatSync(path).isFile()) changed(assetName);
  const content = readFileSync(path);
  if (!content.length) changed(assetName);
  return { assetName, content, sha256: sha256Hex(content) };
}

// Reuse the desktop verifier, including the version in the authenticated comment.
// Check the signed filename too: both targets share the same updater public key.
export function verifySignedUpdate(file: string, name: string, version: string, publicKey: string, signature: string) {
  execFileSync("cargo", ["run", "--locked", "--quiet", "-p", "update-verifier", "--", file, version], {
    env: withoutUpdaterCredentials(),
    input: publicKey.trim() + "\n" + signature, timeout: 120000, stdio: ["pipe", "ignore", "inherit"],
  });
  const comment = Buffer.from(signature, "base64").toString("utf8").split(/\r?\n/)[2];
  const names = comment?.split("\t").filter(field => field.startsWith("file:"));
  if (names?.length !== 1 || names[0] !== "file:" + name) changed(name);
}

export function verifySource(directory: string, target: Target, version: string, commit: string, digest: string, key: string) {
  const name = target + ".source.txt";
  const proof = read(directory, name);
  const sig = read(directory, name + ".sig");
  if (proof.content.toString() !== commit + "\n" + digest + "\n") changed("candidate commit mismatch or archive digest");
  verifySignedUpdate(join(directory, name), name, version, key, sig.content.toString().trim());
  if (read(directory, name).sha256 !== proof.sha256) changed(name);
  return [proof, sig];
}

export function readUpdateSet(directory: string, version: string, targets: Target[], key: string) {
  const index = read(directory, "latest.json");
  const metadata = JSON.parse(index.content.toString("utf8"));
  const date = metadata?.pub_date;
  if (Object.keys(metadata ?? {}).some(k => !["version", "notes", "platforms", "pub_date"].includes(k)) ||
      (date !== undefined && (typeof date !== "string" || !Number.isFinite(Date.parse(date)) ||
        new Date(date).toISOString() !== date))) changed("latest.json");
  const platforms = metadata?.platforms as Record<string, Entry>;
  if (!platforms || typeof platforms !== "object" || Object.keys(platforms).length !== targets.length ||
      metadata.version !== version || typeof metadata.notes !== "string" || !metadata.notes.trim()) changed("latest.json");
  const assets: Asset[] = [];
  for (const target of targets) {
    const name = updateName(version, target);
    const archive = read(directory, name);
    const sig = read(directory, name + ".sig");
    const signature = sig.content.toString("utf8").trim();
    const entry = platforms[target];
    if (!entry || Object.keys(entry).length !== 2 || entry.signature !== signature ||
        entry.url !== "https://github.com/sdablehq/sdable/releases/download/v" + version + "/" + name) changed(name);
    verifySignedUpdate(join(directory, name), name, version, key, signature);
    // The verifier opens the file independently. A changed path cannot substitute bytes for delivery.
    if (read(directory, name).sha256 !== archive.sha256) changed(name);
    assets.push(archive, sig);
  }
  return { assets, index, metadata, platforms };
}

export function updateAssets(root: string, version: string, commit: string, expected?: Record<string, string>) {
  const directory = join(root, "target/release/bundle/updater");
  const key = readFileSync(join(root, "config/app-updater-v1.pub"), "utf8");
  const targets: Target[] = [mac];
  const dual = existsSync(join(directory, mac + ".source.txt")) || existsSync(join(directory, windows + ".source.txt"));
  if (dual) targets.push(windows);
  else if (existsSync(join(directory, updateName(version, windows)))) changed("missing dual candidate receipt");
  const { assets, index } = readUpdateSet(directory, version, targets, key);
  if (dual) {
    for (const target of targets) {
      const archive = assets.find(asset => asset.assetName === updateName(version, target))!;
      verifySource(directory, target, version, commit, archive.sha256, key);
    }
  }
  assets.push(index);
  if (expected && (Object.keys(expected).length !== assets.length || assets.some(a => expected[a.assetName] !== a.sha256))) {
    changed("retained update set");
  }
  return assets;
}
