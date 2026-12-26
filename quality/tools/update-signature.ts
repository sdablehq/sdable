import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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
  console.log("Verified an ephemeral updater signature and rejected truncation and payload changes");
} finally {
  rmSync(root, { recursive: true, force: true, maxRetries: 5 });
}
