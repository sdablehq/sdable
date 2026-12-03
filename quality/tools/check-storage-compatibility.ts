import { existsSync, readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { resolve, join } from "node:path";
import { fileURLToPath } from "node:url";
import { observationStorageManifest } from "@sdable/service-runtime/observation";
import { publishBytes } from "@sdable/node-operations/publication";
import {
  normalizeManifest,
  validateCompatibilityManifest,
  type ApplicationStorageManifest,
  type StorageCompatibilityManifest,
} from "@sdable/build-tools/storage-compatibility";

const root = fileURLToPath(new URL("../..", import.meta.url));

function main(): void {
  const args = process.argv.slice(2), executableIndex = args.indexOf("--executable");
  const executable = args[executableIndex + 1];
  if (executableIndex < 0 || !executable) throw new Error("Usage: check-storage-compatibility.ts --executable PATH [--publish PATH]");
  const result = spawnSync(resolve(executable), ["--sdable-storage-manifest"], {encoding:"utf8"});
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(result.stderr || "Compiled manifest export failed");
  const app: ApplicationStorageManifest = JSON.parse(result.stdout) as ApplicationStorageManifest;
  const manifest = normalizeManifest(app, observationStorageManifest("tauri"));
  const lock = join(root,"release/storage-compatibility-lock.json");
  if (!existsSync(lock)) throw new Error("Storage compatibility baseline is not finalized; production cutover and acceptance remain required");
  validateCompatibilityManifest(manifest, JSON.parse(readFileSync(lock,"utf8")) as StorageCompatibilityManifest);
  const publish = args.indexOf("--publish");
  const publishPath = args[publish + 1];
  if (publish >= 0) {
    if (!publishPath) throw new Error("--publish requires a path");
    publishBytes(resolve(publishPath), JSON.stringify(manifest,null,2)+"\n", {mode:"createNew"});
  }
  console.log("Storage compatibility manifest verified: " + manifest.formats.length + " formats.");
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {main();} catch(error) {console.error(error instanceof Error ? error.message : String(error)); process.exitCode=1;}
}
