import { productionFeedTarget } from "../desktop-target.ts";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { sha256Hex } from "./app-release.ts";
import { ReleaseCandidateError } from "./candidate.ts";

export function updateAssets(root: string, version: string, expected?: Record<string, string>) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new ReleaseCandidateError("invalid_version", version);
  const archive = "Sdable_" + version + "_aarch64.app.tar.gz";
  const names = [archive, archive + ".sig", "latest.json"];
  const assets = names.map(assetName => {
    const content = readFileSync(join(root, "target/release/bundle/updater", assetName));
    const sha256 = sha256Hex(content);
    if (!content.length || (expected && expected[assetName] !== sha256)) {
      throw new ReleaseCandidateError("material_changed", assetName);
    }
    return { assetName, content, sha256 };
  });
  const manifest = JSON.parse(assets[2]!.content.toString("utf8"));
  const platform = manifest.platforms?.[productionFeedTarget];
  if (manifest.version !== version || !platform || Object.keys(manifest.platforms).length !== 1 ||
      platform.url !== "https://github.com/sdablehq/sdable/releases/download/v" + version + "/" + archive ||
      platform.signature !== assets[1]!.content.toString("utf8").trim() || !manifest.notes?.trim()) {
    throw new ReleaseCandidateError("material_changed", "Invalid App update metadata");
  }
  return assets;
}
