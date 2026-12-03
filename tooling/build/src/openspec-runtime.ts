import { createHash } from "node:crypto";
import {
  existsSync,
  lstatSync,
  readFileSync,
  readdirSync,
  realpathSync,
} from "node:fs";
import { resolve, sep } from "node:path";

export const managedOpenSpecPackage = "@fission-ai/openspec";
export const managedOpenSpecCliEntry = "openspec/package/bin/openspec.js";

interface ManagedOpenSpecManifest {
  package: typeof managedOpenSpecPackage;
  version: string;
  node: string;
  workflowProfile: "core";
  integrity: string;
  cliEntry: string;
  cliDigest: string;
  packageDigest: string;
  runtimeTreeDigest: string;
}

export interface ManagedOpenSpecRuntimeIdentity {
  package: typeof managedOpenSpecPackage;
  version: string;
  node: string;
  workflowProfile: "core";
  integrity: string;
  cliEntry: string;
  cliDigest: string;
  packageDigest: string;
  runtimeTreeDigest: string;
  cli: string;
  digest: string;
}

export function fileDigest(path: string): string {
  return `sha256:${createHash("sha256").update(readFileSync(path)).digest("hex")}`;
}

export function digestRuntimeTree(packageRoot: string, dependenciesRoot: string): string {
  const files: Array<{ path: string; file: string }> = [];
  const visit = (prefix: string, directory: string) => {
    if (!lstatSync(directory).isDirectory()) {
      throw new Error(`Runtime tree is not a directory: ${directory}`);
    }
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      if (prefix === "package" && entry.name === "openspec-bundle.json") continue;
      const file = resolve(directory, entry.name);
      const logical = `${prefix}/${entry.name}`;
      if (entry.isDirectory()) visit(logical, file);
      else if (entry.isFile()) files.push({ path: logical, file });
      else throw new Error(`Managed OpenSpec runtime tree contains an unsupported entry: ${file}`);
    }
  };
  visit("package", packageRoot);
  visit("node_modules", dependenciesRoot);
  files.sort((left, right) =>
    left.path < right.path ? -1 : left.path > right.path ? 1 : 0,
  );
  const digest = createHash("sha256").update("sdable-openspec-runtime-tree-v1\0");
  for (const file of files) {
    digest.update(file.path).update("\0").update(readFileSync(file.file));
  }
  return `sha256:${digest.digest("hex")}`;
}

export function inspectManagedOpenSpecRuntime(
  directory: string,
): ManagedOpenSpecRuntimeIdentity {
  const root = resolve(directory);
  const manifestPath = resolve(root, "openspec-bundle.json");
  if (!existsSync(manifestPath)) {
    throw new Error(
      `Managed OpenSpec runtime is unavailable at ${root}; run the desktop runtime preparation`,
    );
  }
  const manifestBytes = readFileSync(manifestPath);
  const manifest = JSON.parse(manifestBytes.toString("utf8")) as Partial<ManagedOpenSpecManifest>;
  if (
    manifest.package !== managedOpenSpecPackage ||
    typeof manifest.version !== "string" ||
    !/^[\x21-\x7E]+$/.test(manifest.version) ||
    typeof manifest.node !== "string" ||
    manifest.workflowProfile !== "core" ||
    typeof manifest.integrity !== "string" ||
    !isSha512Integrity(manifest.integrity) ||
    !isManagedOpenSpecCliEntry(manifest.cliEntry) ||
    !isSha256Digest(manifest.cliDigest) ||
    !isSha256Digest(manifest.packageDigest) ||
    !isSha256Digest(manifest.runtimeTreeDigest)
  ) {
    throw new Error(`Unexpected managed OpenSpec runtime at ${root}`);
  }
  const node = manifest.node;
  const cliEntry = manifest.cliEntry;
  const minimum = minimumNodeVersion(node);
  const current = parseStableNodeVersion(process.versions.node);
  if (!current || current < minimum) {
    throw new Error(
      `Node ${process.versions.node} does not satisfy managed OpenSpec requirement ${node}`,
    );
  }
  const packageRoot = resolve(root, "package");
  if (!lstatSync(packageRoot).isDirectory()) {
    throw new Error(
      `Managed OpenSpec package root is not a regular directory: ${packageRoot}`,
    );
  }
  const duplicatePackage = resolve(
    root,
    "node_modules",
    ...managedOpenSpecPackage.split("/"),
  );
  const packageManagerBin = resolve(root, "node_modules/.bin");
  const forbiddenEntries: Array<[string, string]> = [
    [duplicatePackage, "Managed OpenSpec runtime contains a sibling flat package"],
    [packageManagerBin, "Managed OpenSpec runtime contains package-manager bin links"],
  ];
  for (const [path, message] of forbiddenEntries) {
    if (layoutEntryExists(path)) throw new Error(message);
  }
  const cli = managedOpenSpecCliPath(root, cliEntry);
  if (!existsSync(cli)) {
    throw new Error(`Managed OpenSpec CLI is unavailable at ${cli}`);
  }
  const packageFile = resolve(packageRoot, "package.json");
  if (
    !existsSync(packageFile) ||
    fileDigest(packageFile) !== manifest.packageDigest ||
    fileDigest(cli) !== manifest.cliDigest
  ) {
    throw new Error("Managed OpenSpec runtime file identity does not match its manifest");
  }
  const packageIdentity = JSON.parse(readFileSync(packageFile, "utf8")) as {
    name?: unknown;
    version?: unknown;
    engines?: { node?: unknown };
  };
  if (
    packageIdentity.name !== manifest.package ||
    packageIdentity.version !== manifest.version ||
    packageIdentity.engines?.node !== node
  ) {
    throw new Error("Managed OpenSpec package identity does not match its manifest");
  }
  const packageDirectory = realpathSync(packageRoot);
  if (!realpathSync(cli).startsWith(`${packageDirectory}${sep}`)) {
    throw new Error("Managed OpenSpec CLI escapes its package root");
  }
  const dependenciesRoot = resolve(root, "node_modules");
  if (
    !lstatSync(dependenciesRoot).isDirectory() ||
    digestRuntimeTree(packageRoot, dependenciesRoot) !== manifest.runtimeTreeDigest
  ) {
    throw new Error(
      "Managed OpenSpec runtime tree identity does not match its manifest",
    );
  }
  return {
    package: manifest.package,
    version: manifest.version,
    node,
    workflowProfile: manifest.workflowProfile,
    integrity: manifest.integrity,
    cliEntry,
    cliDigest: manifest.cliDigest,
    packageDigest: manifest.packageDigest,
    runtimeTreeDigest: manifest.runtimeTreeDigest,
    cli,
    digest: `sha256:${createHash("sha256").update(manifestBytes).digest("hex")}`,
  };
}

function isManagedOpenSpecCliEntry(value: unknown): value is string {
  return (
    typeof value === "string" &&
    value.startsWith("openspec/package/") &&
    !value.includes("\\") &&
    value
      .split("/")
      .every((part) => part && part !== "." && part !== "..")
  );
}

function managedOpenSpecCliPath(runtimeRoot: string, entry: string): string {
  return resolve(runtimeRoot, entry.slice("openspec/".length));
}

function isSha256Digest(value: unknown): value is string {
  return (
    typeof value === "string" &&
    /^sha256:[0-9a-f]{64}$/.test(value)
  );
}

function layoutEntryExists(path: string) {
  try {
    lstatSync(path);
    return true;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
    throw error;
  }
}

function isSha512Integrity(value: unknown): value is string {
  return typeof value === "string" &&
    value.length >= 32 &&
    /^sha512-[A-Za-z0-9+/]+={0,2}$/.test(value);
}

function minimumNodeVersion(requirement: string): [number, number, number] {
  const match = /^>=(\d+)\.(\d+)\.(\d+)$/.exec(requirement);
  if (!match) {
    throw new Error(`Unsupported Node requirement in OpenSpec manifest: ${requirement}`);
  }
  const parts = match.slice(1, 4);
  if (parts.some((part) =>
    (part.length > 1 && part.startsWith("0")) ||
    !Number.isSafeInteger(Number(part))
  )) {
    throw new Error(`Unsupported Node requirement in OpenSpec manifest: ${requirement}`);
  }
  return [Number(parts[0]), Number(parts[1]), Number(parts[2])];
}

function parseStableNodeVersion(
  value: string,
): [number, number, number] | null {
  const match = /^v?(\d+)\.(\d+)\.(\d+)(?:\+[0-9A-Za-z.-]+)?$/.exec(value.trim());
  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : null;
}
