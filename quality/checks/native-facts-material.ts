import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";
import { homedir } from "node:os";
import { spawnSync } from "node:child_process";
import { digestBuildInputs } from "../../tooling/build/src/build-cache.ts";

export async function connectorSourceDigest(root: string) {
  return digestBuildInputs({ namespace: "native-facts-source-v1", paths: [
    ...["connectors/catalog/catalog.json", "connectors/catalog/catalog.schema.json"]
      .map(label => ({ label, path: join(root, label) })),
  ] });
}
export function currentConnectorArchive(root: string, explicit: string) {
  const catalog = JSON.parse(readFileSync(join(root, "connectors/catalog/catalog.json"), "utf8")) as {
    connectors: { adapter: string; package: string; version: string; integrity: string }[];
  };
  const owner = catalog.connectors.find(item => item.adapter === "codex");
  assert.ok(owner, "Codex identity is missing from the catalog");
  const archive = resolve(root, explicit);
  const bytes = readFileSync(archive);
  const integrity = `sha512-${createHash("sha512").update(bytes).digest("base64")}`;
  assert.equal(integrity, owner.integrity, "Archive differs from catalog integrity");
  const unpack = (path: string) => {
    const result = spawnSync("tar", ["-xOf", archive, path], { maxBuffer: 32 * 1024 * 1024 });
    assert.equal(result.status, 0, "Current Connector archive is missing or incomplete");
    return result.stdout;
  };
  const manifest = JSON.parse(unpack("package/package.json").toString()) as { name: string; version: string };
  assert.equal(manifest.name, owner.package);
  assert.equal(manifest.version, owner.version);
  const artifactSha256 = createHash("sha256").update(unpack("package/dist/index.js")).digest("hex");
  return { archive, package: owner.package, version: owner.version, integrity, artifactSha256 };
}
export function isolateCodexAuthentication(temporary: string, sourceHome = process.env.CODEX_HOME ?? join(homedir(), ".codex")) {
  const destination = join(temporary, "codex-profile");
  assert.ok(!existsSync(destination), "Native test profile must be fresh");
  mkdirSync(destination, { mode: 0o700 });
  const auth = join(destination, "auth.json");
  try { copyFileSync(join(sourceHome, "auth.json"), auth); chmodSync(auth, 0o600); }
  catch { rmSync(destination, { recursive: true, force: true }); throw new Error("Native test authentication material is unavailable"); }
  return { directory: destination, cleanup: () => rmSync(auth, { force: true }) };
}
