import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  normalizeManifest,
  validateCompatibilityManifest,
  type StorageCompatibilityManifest,
} from "./storage-compatibility.ts";

const root = fileURLToPath(new URL("../../..", import.meta.url));
const baselinePath = join(root, "release/storage-compatibility-lock.json");
const baseline = (path: string): StorageCompatibilityManifest =>
  JSON.parse(readFileSync(path, "utf8")) as StorageCompatibilityManifest;

export function verifyApplicationStorage(
  executable: string,
  { lockPath = baselinePath }: { lockPath?: string } = {},
): StorageCompatibilityManifest {
  const result = spawnSync(executable, ["--sdable-storage-manifest"], { encoding: "utf8" });
  if (result.error || result.status !== 0) throw new Error(result.error?.message ?? result.stderr ?? "Compiled storage manifest export failed");
  const current = normalizeManifest(
    JSON.parse(result.stdout) as Parameters<typeof normalizeManifest>[0],
    { manifestVersion: 1, formats: [] },
  );
  const previous = baseline(lockPath);
  return validateCompatibilityManifest(current, {
    ...previous, formats: previous.formats.filter(format => !format.scope.startsWith("runtime.")),
    absorbedFormats: (previous.absorbedFormats ?? []).filter(format => !format.scope.startsWith("runtime.")),
    retirements: (previous.retirements ?? []).filter(format => !format.scope.startsWith("runtime.")),
  });
}
