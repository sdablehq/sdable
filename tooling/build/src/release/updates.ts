import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { extractChangelogSection, prependChangelogSection, promoteUnreleased } from "./changelog.ts";
import { ReleaseCandidateError } from "./candidate.ts";
import type { ReleaseFramework, ReleaseProduct } from "./framework.ts";

export interface ReleaseUpdate {
  readonly path: string;
  readonly createIfMissing?: boolean;
  readonly updater: { updateContent(content: string): string };
}

interface ExtraFile {
  readonly type: string;
  readonly path: string;
  readonly jsonpath: string;
}

function jsonUpdate(path: string, transform: (value: Record<string, unknown>) => void): ReleaseUpdate {
  return {
    path,
    updater: {
      updateContent(content) {
        const parsed: Record<string, unknown> = JSON.parse(content);
        transform(parsed);
        return `${JSON.stringify(parsed, null, 2)}\n`;
      },
    },
  };
}

export function cargoLockUpdate(version: string): ReleaseUpdate {
  return {
    path: "Cargo.lock",
    updater: {
      updateContent(content) {
        const pattern = /(\[\[package\]\]\nname = "sdable-desktop"\nversion = ")[^"]*(")/;
        if (!pattern.test(content)) throw new ReleaseCandidateError("invalid_version_file", "Cargo.lock: 缺少 sdable-desktop 版本");
        return content.replace(pattern, `$1${version}$2`);
      },
    },
  };
}

export function releaseManifestUpdate(productRoot: string, version: string): ReleaseUpdate {
  return jsonUpdate(".release-please-manifest.json", value => {
    value[productRoot] = version;
  });
}

function extraFileUpdate(update: ExtraFile, version: string): ReleaseUpdate {
  const path = update.path.startsWith("/") ? update.path.slice(1) : update.path;
  if (update.type === "json") {
    if (update.jsonpath !== "$.version") {
      throw new ReleaseCandidateError("unsupported_update", `${path}: 不支持的 JSON 版本路径 ${update.jsonpath}`);
    }
    return jsonUpdate(path, value => { value.version = version; });
  }
  if (update.type === "toml") {
    if (update.jsonpath !== "$.package.version") {
      throw new ReleaseCandidateError("unsupported_update", `${path}: 不支持的 TOML 版本路径 ${update.jsonpath}`);
    }
    return tomlUpdate(path, version);
  }
  throw new ReleaseCandidateError("unsupported_update", `${path}: 不支持的版本文件类型 ${update.type}`);
}

function tomlUpdate(path: string, version: string): ReleaseUpdate {
  return {
    path,
    updater: {
      updateContent(content) {
        const match = /^(\[package\][^\n]*\n[\s\S]*?^version\s*=\s*)"[^"]*"/m.exec(content);
        if (!match) throw new ReleaseCandidateError("invalid_version_file", `${path}: 缺少 [package].version`);
        return content.replace(match[0], `${match[1]}"${version}"`);
      },
    },
  };
}

export function versionFileUpdates(input: {
  readonly framework: ReleaseFramework;
  readonly product: ReleaseProduct;
  readonly version: string;
  readonly changelogEntries?: readonly string[];
}): ReleaseUpdate[] {
  const entry = input.framework.config.packages[input.product.root];
  if (!entry) throw new ReleaseCandidateError("missing_release_config", `${input.product.id}: 缺少 Release Please 配置`);
  const versionFile = entry["version-file"] ?? "version.txt";
  const updates: ReleaseUpdate[] = [
    { path: `${input.product.root}/${versionFile}`, updater: { updateContent: () => `${input.version}\n` } },
    ...(entry["extra-files"] ?? []).map(file => extraFileUpdate(file, input.version)),
    releaseManifestUpdate(input.product.root, input.version),
  ];
  if (input.product.id === "app") updates.push(cargoLockUpdate(input.version));
  const changelog = `${input.product.root}/CHANGELOG.md`;
  updates.push({
    path: changelog,
    updater: {
      updateContent(content) {
        return prependChangelogSection(content, input.version, input.changelogEntries ?? []);
      },
    },
  });
  return updates;
}

export function idempotentChangelogUpdate(update: ReleaseUpdate, version: string): ReleaseUpdate {
  return {
    path: update.path,
    ...(update.createIfMissing === undefined ? {} : { createIfMissing: update.createIfMissing }),
    updater: {
      updateContent(content) {
        if (extractChangelogSection(content, version)) return content;
        return promoteUnreleased(content, version) ?? update.updater.updateContent(content);
      },
    },
  };
}

export function augmentReleasePleaseUpdates(product: ReleaseProduct, version: string, updates: readonly ReleaseUpdate[]): ReleaseUpdate[] {
  const augmented = updates.map(update =>
    update.path.endsWith("/CHANGELOG.md") ? idempotentChangelogUpdate(update, version) : update);
  if (product.id === "app" && !augmented.some(update => update.path === "Cargo.lock")) {
    augmented.push(cargoLockUpdate(version));
  }
  if (!augmented.some(update => update.path === ".release-please-manifest.json")) {
    augmented.push(releaseManifestUpdate(product.root, version));
  }
  return augmented;
}

export function applyReleaseUpdates(
  root: string,
  updates: readonly ReleaseUpdate[],
  skip: ReadonlySet<string> = new Set(),
): string[] {
  const changed: string[] = [];
  for (const update of updates) {
    if (skip.has(update.path)) continue;
    const file = resolve(root, update.path);
    if (!file.startsWith(`${resolve(root)}/`)) {
      throw new ReleaseCandidateError("unsafe_update_path", `版本更新路径越界：${update.path}`);
    }
    if (!existsSync(file) && !update.createIfMissing) {
      throw new ReleaseCandidateError("missing_version_file", `版本文件不存在：${update.path}`);
    }
    const current = existsSync(file) ? readFileSync(file, "utf8") : "";
    const next = update.updater.updateContent(current);
    if (next !== current) {
      writeFileSync(file, next);
      changed.push(update.path);
    }
  }
  return changed;
}

export function readReleaseFile(root: string, path: string): string {
  return readFileSync(join(root, path), "utf8");
}
