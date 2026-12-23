import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { isJsTestFile, isRustTestFile } from "../tools/test-source-paths.ts";

const RUST_PROVIDERS = "apps/desktop/host/src/agent_runtime/providers";
const RUST_ASSEMBLY = new Set([
  "apps/desktop/host/src/agent_runtime.rs",
  `${RUST_PROVIDERS}/mod.rs`,
]);
const RUST_SHARED_MODULES = new Set([
  "mod",
  "model_discovery",
  "context_compaction",
  "instruction_hook",
  "internal_retry",
]);
const RUST_CONTRACT_NAMES = new Set([
  "AcpProviderDefinition",
  "AcpProviderId",
  "ProviderDefinition",
  "ProviderLaunchMaterial",
  "ProviderLocalHooks",
  "ProviderNativeObservation",
  "ProviderObservationChange",
  "ProviderRetryObservation",
  "ProviderTurnObservation",
  "SupplementDelivery",
  "WarmupResidue",
  "base_client_capabilities",
  "provider_definition",
  "session_title_meta",
]);
const TS_ADAPTERS = "apps/desktop/sidecars/acp";
const TS_ASSEMBLY = new Set([`${TS_ADAPTERS}/sdable-acp-bridge.ts`]);
const CATALOG = "connectors/catalog/catalog.json";

const skippedDirectories = new Set([".git", ".runtime", ".sdable", ".test-results", ".worktrees", "dist", "node_modules", "target"]);

export interface ProviderOwnershipResult {
  files: number;
  issues: string[];
}

function providerSlugs(root: string): string[] {
  const slugs = new Set(["custom"]);
  const catalog = path.join(root, CATALOG);
  if (existsSync(catalog)) {
    const value = JSON.parse(readFileSync(catalog, "utf8")) as {
      connectors?: { adapter?: unknown }[];
    };
    for (const connector of value.connectors ?? []) {
      if (typeof connector.adapter === "string") slugs.add(connector.adapter);
    }
  }
  return [...slugs].filter(slug => /^[a-z][a-z0-9]*$/.test(slug));
}

function walk(root: string, directory: string, files: string[]): void {
  const absolute = path.join(root, directory);
  if (!existsSync(absolute)) return;
  for (const entry of readdirSync(absolute, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (!skippedDirectories.has(entry.name)) walk(root, path.join(directory, entry.name), files);
    } else if (entry.isFile()) files.push(path.join(directory, entry.name));
  }
}

function relativeImport(root: string, importer: string, specifier: string): string | undefined {
  if (!specifier.startsWith("./") && !specifier.startsWith("../")) return undefined;
  const resolved = path.posix.normalize(path.posix.join(path.posix.dirname(importer), specifier));
  const candidates = [resolved, `${resolved}.ts`, `${resolved}.tsx`, `${resolved}/index.ts`];
  return candidates.find(
    candidate => !candidate.startsWith("../") && existsSync(path.resolve(root, candidate)),
  );
}

function rustOwner(file: string, slugs: readonly string[]): string | undefined {
  if (!file.startsWith(`${RUST_PROVIDERS}/`)) return undefined;
  const relative = file.slice(RUST_PROVIDERS.length + 1);
  if (relative.includes("/")) {
    const directory = relative.split("/")[0]!;
    return slugs.includes(directory) ? directory : undefined;
  }
  const stem = relative.replace(/\.rs$/, "");
  if (RUST_SHARED_MODULES.has(stem)) return undefined;
  const prefix = stem.split("_")[0]!;
  return slugs.includes(prefix) ? prefix : undefined;
}

function tsOwner(file: string, slugs: readonly string[]): string | undefined {
  if (!file.startsWith(`${TS_ADAPTERS}/`)) return undefined;
  const relative = file.slice(TS_ADAPTERS.length + 1);
  if (relative.includes("/")) {
    const directory = relative.split("/")[0]!;
    return slugs.includes(directory) ? directory : undefined;
  }
  const stem = relative.replace(/\.[^./]+$/, "");
  const prefix = stem.split("-")[0]!;
  return slugs.includes(prefix) ? prefix : undefined;
}

function braceDelta(line: string): number {
  let delta = 0;
  for (const character of line) {
    if (character === "{") delta += 1;
    else if (character === "}") delta -= 1;
  }
  return delta;
}

function productionRust(source: string): string[] {
  const output: string[] = [];
  let skipping = 0;
  let testGated = false;
  for (const line of source.split("\n")) {
    const trimmed = line.trim();
    if (skipping > 0) {
      skipping += braceDelta(line);
      if (skipping < 0) skipping = 0;
      continue;
    }
    if (testGated) {
      if (trimmed.startsWith("#[")) continue;
      testGated = false;
      const delta = braceDelta(line);
      if (delta > 0) skipping = delta;
      continue;
    }
    if (/^#\[cfg\((?:all\()?test\b/.test(trimmed)) {
      testGated = true;
      continue;
    }
    if (trimmed.length) output.push(line);
  }
  return output;
}

function importedNames(value: string): string[] {
  return value
    .split(",")
    .map(part => part.trim())
    .filter(Boolean)
    .map(part => part.split(/\s+as\s+/)[0]!.trim());
}

function inspectRust(file: string, source: string, slugs: readonly string[]): string[] {
  const issues: string[] = [];
  const owner = rustOwner(file, slugs);
  const assembly = RUST_ASSEMBLY.has(file);
  for (const line of productionRust(source)) {
    for (const match of line.matchAll(
      /\bproviders(?:\s*::\s*\{([^}]*)\}|\s*::\s*([A-Za-z_][A-Za-z0-9_]*))/g,
    )) {
      const group = match[1];
      if (group !== undefined) {
        for (const name of importedNames(group)) {
          const segment = name.split("::")[0]!;
          const target = rustOwner(`${RUST_PROVIDERS}/${segment}.rs`, slugs);
          if (RUST_CONTRACT_NAMES.has(name) || RUST_SHARED_MODULES.has(segment)) continue;
          if (assembly) continue;
          if (target && owner === undefined) {
            issues.push(`${file}: common module imports provider-private ${name}`);
          } else if (target && owner !== undefined && owner !== target) {
            issues.push(`${file}: ${owner} adapter imports ${target} private implementation ${name}`);
          } else if (!RUST_CONTRACT_NAMES.has(name)) {
            issues.push(`${file}: common module imports provider-private re-export ${name}`);
          }
        }
        continue;
      }
      const segment = match[2]!;
      if (RUST_CONTRACT_NAMES.has(segment) || RUST_SHARED_MODULES.has(segment)) continue;
      const target = rustOwner(`${RUST_PROVIDERS}/${segment}.rs`, slugs);
      if (!target || assembly) continue;
      if (owner === undefined) {
        issues.push(`${file}: common module imports provider-private ${segment}`);
      } else if (owner !== target) {
        issues.push(`${file}: ${owner} adapter imports ${target} private implementation ${segment}`);
      }
    }
    if (owner === undefined) continue;
    for (const match of line.matchAll(/\bsuper(?:\s*::\s*super)*\s*::\s*([a-z][a-z0-9_]*)\b/g)) {
      const segment = match[1]!;
      const target = rustOwner(`${RUST_PROVIDERS}/${segment}.rs`, slugs);
      if (!target || assembly || owner === target) continue;
      issues.push(`${file}: ${owner} adapter imports ${target} private implementation ${segment}`);
    }
  }
  return issues;
}

function inspectTypeScript(
  root: string,
  file: string,
  source: string,
  slugs: readonly string[],
): string[] {
  const issues: string[] = [];
  const owner = tsOwner(file, slugs);
  const assembly = TS_ASSEMBLY.has(file);
  const specifiers = [
    ...source.matchAll(/(?:\bfrom\s+|\bimport\s*\(\s*|\brequire\s*\(\s*)["']([^"']+)["']/g),
    ...source.matchAll(/\bimport\s+["']([^"']+)["']/g),
  ].map(match => match[1]!);
  for (const specifier of specifiers) {
    const target = relativeImport(root, file, specifier);
    if (!target) continue;
    const targetOwner = tsOwner(target, slugs);
    if (!targetOwner || assembly || owner === targetOwner) continue;
    if (owner === undefined) {
      issues.push(`${file}: common module imports ${targetOwner} private implementation ${target}`);
    } else {
      issues.push(`${file}: ${owner} adapter imports ${targetOwner} private implementation ${target}`);
    }
  }
  return issues;
}

export function inspectProviderOwnership(
  root = process.cwd(),
  files?: readonly string[],
): ProviderOwnershipResult {
  const slugs = providerSlugs(root);
  const listed = files ? [...files] : [];
  if (!files) walk(root, "", listed);
  const issues: string[] = [];
  let inspected = 0;
  for (const file of listed) {
    if (
      file.startsWith("third-party/") ||
      file.startsWith("quality/") ||
      file.includes("node_modules/")
    ) {
      continue;
    }
    const isRust = file.endsWith(".rs");
    const isTypeScript = /\.(?:ts|tsx|mts|cts)$/.test(file);
    if (!isRust && !isTypeScript) continue;
    if (isRust ? isRustTestFile(file) : isJsTestFile(file)) continue;
    const absolute = path.resolve(root, file);
    if (!existsSync(absolute) || !statSync(absolute).isFile()) continue;
    inspected += 1;
    const source = readFileSync(absolute, "utf8");
    if (isRust) issues.push(...inspectRust(file, source, slugs));
    else issues.push(...inspectTypeScript(root, file, source, slugs));
  }
  return { files: inspected, issues };
}
