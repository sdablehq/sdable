import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { assembleCandidates } from "../../tooling/build/src/release/assemble-updates.ts";
import { updateAssets, updateName } from "../../tooling/build/src/release/update-assets.ts";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = mkdtempSync(join(tmpdir(), "sdable-signature-"));
const file = join(root, "fixture.bin");
const cli = resolve("apps/desktop/node_modules/@tauri-apps/cli/tauri.js");
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.toUpperCase().startsWith("TAURI_SIGNING_")));
function signer(args: string[]) {
  const result = spawnSync(process.execPath, [cli, "signer", ...args], { env, timeout: 60000, stdio: "ignore" });
  if (result.error) throw result.error;
  assert.equal(result.status, 0, "Ephemeral updater fixture creation failed");
}
function verified(publicKey: string, signature: string, version = "1.0.0") {
  const result = spawnSync("cargo", ["run", "--locked", "--quiet", "-p", "update-verifier", "--", file, version],
    { input: publicKey + "\n" + signature, env, timeout: 120000, stdio: ["pipe", "ignore", "ignore"] });
  if (result.error) throw result.error;
  assert.ok(result.status === 0 || result.status === 1);
  return result.status === 0;
}
try {
  const key = join(root, "fixture");
  signer(["generate", "--ci", "-w", key]);
  writeFileSync(file, "first");
  signer(["sign", "-f", key, "-p", "", "--app-version", "1.0.0", file]);
  const publicKey = readFileSync(key + ".pub", "utf8").trim();
  const signature = readFileSync(file + ".sig", "utf8").trim();
  assert.ok(verified(publicKey, signature));
  assert.equal(verified(publicKey, signature, "1.0.1"), false);
  assert.equal(verified(publicKey, signature.slice(0, -10)), false);
  writeFileSync(file, "second");
  assert.equal(verified(publicKey, signature), false);
  const version = "1.0.0";
  const commit = "a".repeat(40);
  const destination = join(root, "target/release/bundle/updater");
  mkdirSync(join(root, "target/release/bundle"), { recursive: true });
  mkdirSync(join(root, "config"));
  writeFileSync(join(root, "config/app-updater-v1.pub"), publicKey);
  function candidate(target: "darwin-aarch64" | "windows-x86_64") {
    const dir = join(root, target);
    mkdirSync(dir);
    const name = updateName(version, target);
    const archive = join(dir, name);
    writeFileSync(archive, "synthetic " + target);
    signer(["sign", "-f", key, "-p", "", "--app-version", version, archive]);
    const signature = readFileSync(archive + ".sig", "utf8").trim();
    const url = "https://github.com/sdablehq/sdable/releases/download/v" + version + "/" + name;
    const receipt = join(dir, target + ".source.txt");
    writeFileSync(receipt, commit + "\n" + createHash("sha256").update(readFileSync(archive)).digest("hex") + "\n");
    signer(["sign", "-f", key, "-p", "", "--app-version", version, receipt]);
    writeFileSync(join(dir, "latest.json"), JSON.stringify({ version, notes: "test", pub_date: new Date().toISOString(), platforms: { [target]: { url, signature } } }));
    return dir;
  }
  const macDirectory = candidate("darwin-aarch64");
  const windowsDirectory = candidate("windows-x86_64");
  const assemble = () => assembleCandidates({ macDirectory, windowsDirectory, destination, version, commit, publicKey });
  const proof = join(windowsDirectory, "windows-x86_64.source.txt");
  const receipt = readFileSync(proof, "utf8");
  writeFileSync(proof, receipt.replace(commit, "b".repeat(40)));
  assert.throws(assemble, /commit mismatch/);
  assert.ok(!existsSync(destination));
  assert.throws(() => assembleCandidates({ macDirectory, windowsDirectory, destination, version, commit: "b".repeat(40), publicKey }));
  writeFileSync(proof, receipt);
  assemble();
  assert.throws(assemble, /fresh/);
  assert.throws(() => updateAssets(root, version, "b".repeat(40)), /candidate commit/);
  const assets = updateAssets(root, version, commit);
  assert.equal(assets.length, 5);
  const expected = Object.fromEntries(assets.map(a => [a.assetName, a.sha256]));
  assert.equal(updateAssets(root, version, commit, expected).length, 5);
  const index = join(destination, "latest.json");
  const merged = JSON.parse(readFileSync(index, "utf8"));
  const original = readFileSync(index);
  for (const extra of [{ name: version }, { pub_date: "bad" }, { pub_date: "2026-02-30T00:00:00.000Z" }]) {
    writeFileSync(index, JSON.stringify({ ...merged, ...extra }));
    assert.throws(() => updateAssets(root, version, commit), /latest.json/);
  }
  delete merged.platforms["windows-x86_64"];
  writeFileSync(index, JSON.stringify(merged));
  assert.throws(() => updateAssets(root, version, commit), /latest.json/);
  assert.throws(() => updateAssets(root, version, commit, expected), /latest.json/);
  writeFileSync(index, original);
  assert.throws(() => updateAssets(root, version, commit, { ...expected, "latest.json": "stale" }), /retained/);
  const retained = join(destination, "windows-x86_64.source.txt");
  const appleProof = join(destination, "darwin-aarch64.source.txt");
  const macReceipt = readFileSync(appleProof);
  rmSync(retained);
  rmSync(appleProof);
  assert.throws(() => updateAssets(root, version, commit), /receipt/);
  writeFileSync(retained, receipt);
  writeFileSync(appleProof, macReceipt);
  writeFileSync(retained + ".sig", readFileSync(appleProof + ".sig"));
  assert.throws(() => updateAssets(root, version, commit));
  writeFileSync(retained + ".sig", readFileSync(proof + ".sig"));
  writeFileSync(join(destination, updateName(version, "windows-x86_64")), "tampered");
  assert.throws(() => updateAssets(root, version, commit, expected));
  console.log("Verified native signature format, dual update assembly and rejection of mismatched, incomplete and tampered candidates");
} finally {
  rmSync(root, { recursive: true, force: true, maxRetries: 5 });
}
