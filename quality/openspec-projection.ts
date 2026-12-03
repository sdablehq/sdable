import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  lstatSync,
  mkdtempSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  statSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { repositoryRoot } from "./config/test-paths.ts";
import {
  inspectManagedOpenSpecRuntime,
  resolveOpenSpecMaterialRoot,
  type ManagedOpenSpecRuntimeIdentity,
} from "./material-inputs/runtime-material.ts";

export interface ProjectedRequirement {
  capability: string;
  name: string;
  text: string;
  scenarios: { name: string; rawText: string }[];
}

export class OpenSpecProjectionCommandError extends Error {
  readonly code = "openspec_command_failed";
  readonly command: string;
  readonly exitCode: number | null;
  readonly issues: readonly unknown[];

  constructor(
    command: string,
    exitCode: number | null,
    issues: readonly unknown[],
    detail: string,
  ) {
    super(detail);
    this.name = "OpenSpecProjectionCommandError";
    this.command = command;
    this.exitCode = exitCode;
    this.issues = issues;
  }
}

interface SpecEnvelope {
  id: string;
  requirementCount: number;
  requirements: { name: string; text: string; scenarios: { name: string; rawText: string }[] }[];
}

interface ChangeEnvelope {
  id: string;
  deltaCount: number;
  deltas: {
    spec: string;
    operation: "ADDED" | "MODIFIED" | "REMOVED" | "RENAMED";
    requirement?: RequirementEnvelope;
    requirements?: RequirementEnvelope[];
  }[];
}

interface RequirementEnvelope {
  name: string;
  text: string;
  scenarios: { name: string; rawText: string }[];
}

const parserVersion = "quality-openspec-json-v1";
const cacheCapacity = 64;
const projectionCache = new Map<string, readonly ProjectedRequirement[]>();

export function inspectProjectedCurrentSpecs(
  root: string,
  environment: NodeJS.ProcessEnv = process.env,
): readonly ProjectedRequirement[] {
  const specsRoot = path.join(root, "openspec/specs");
  assertProjectDirectory(root, "openspec", "OpenSpec root");
  if (!pathEntryExists(specsRoot)) return [];
  const files = currentSpecFiles(root, specsRoot);
  if (!files.length) return [];
  const sources = files.map(({ file }) => readSpecSource(root, file));
  const inventory = files.map(({ id }, index) => ({ id, digest: sha(sources[index]!) }));
  const identity = openSpecRuntime(environment);
  const context = contextDigest(root);
  const projected = files.flatMap(({ id, file }, index) => {
    const source = sources[index]!;
    const key = cacheKey(identity, sha(source), context, id);
    const cached = projectionCache.get(key);
    if (cached) {
      if (sha(readSpecSource(root, file)) !== sha(source)) {
        throw new Error(`OpenSpec Spec changed during projection: ${id}`);
      }
      if (contextDigest(root) !== context) {
        throw new Error("OpenSpec projection context changed during projection");
      }
      return cached;
    }
    const projected = freezeRequirements(projectSpec(root, identity, id, source));
    if (contextDigest(root) !== context) {
      throw new Error("OpenSpec projection context changed during projection");
    }
    remember(key, projected);
    return projected;
  });
  if (!sameSnapshot(inventory, specSourceSnapshot(root, specsRoot))) {
    throw new Error("OpenSpec Spec inventory changed during projection");
  }
  if (contextDigest(root) !== context) {
    throw new Error("OpenSpec projection context changed during projection");
  }
  return freezeRequirements(projected);
}

export function inspectProjectedChange(
  root: string,
  change: string,
  environment: NodeJS.ProcessEnv = process.env,
): readonly ProjectedRequirement[] {
  const identity = openSpecRuntime(environment);
  const envelope = runOpenSpec(root, identity, [
    "show",
    change,
    "--json",
    "--deltas-only",
    "--no-interactive",
  ], decodeChangeEnvelope);
  if (envelope.id !== change || envelope.deltaCount !== envelope.deltas.length) {
    throw new Error(`OpenSpec show returned inconsistent Change projection for ${change}`);
  }
  return freezeRequirements(envelope.deltas.flatMap((delta) => {
    if (delta.operation === "RENAMED") return [];
    const requirements = delta.requirements?.length ? delta.requirements : delta.requirement ? [delta.requirement] : [];
    if (!requirements.length) throw new Error(`OpenSpec Change ${change} has a ${delta.operation} delta without Requirement content`);
    return requirements.map((requirement) => ({
      capability: delta.spec,
      name: requirement.name,
      text: requirement.text,
      scenarios: requirement.scenarios,
    }));
  }));
}

function projectSpec(root: string, identity: ManagedOpenSpecRuntimeIdentity, id: string, source: Buffer): ProjectedRequirement[] {
  const envelope = runOpenSpec(root, identity, [
    "show",
    id,
    "--type",
    "spec",
    "--json",
    "--no-interactive",
  ], decodeSpecEnvelope);
  if (envelope.id !== id || envelope.requirementCount !== envelope.requirements.length) {
    throw new Error(`OpenSpec show returned inconsistent Spec projection for ${id}`);
  }
  const file = path.join(root, "openspec/specs", id, "spec.md");
  if (sha(readSpecSource(root, file)) !== sha(source)) {
    throw new Error(`OpenSpec Spec changed during projection: ${id}`);
  }
  return envelope.requirements.map((requirement) => ({
    capability: id,
    name: requirement.name,
    text: requirement.text,
    scenarios: requirement.scenarios,
  }));
}

export function currentSpecFiles(root: string, specsRoot = path.join(root, "openspec/specs")) {
  assertProjectDirectory(root, "openspec", "OpenSpec root");
  if (pathEntryExists(specsRoot) && !lstatSync(specsRoot).isDirectory()) {
    throw new Error(`OpenSpec specs root must be a regular directory: ${specsRoot}`);
  }
  const files: { id: string; file: string }[] = [];
  const visit = (directory: string) => {
    for (const entry of readdirSync(directory, { withFileTypes: true })
      .filter(entry => !entry.name.startsWith("."))
      .sort((a, b) => a.name < b.name ? -1 : a.name > b.name ? 1 : 0)) {
      const absolute = path.join(directory, entry.name);
      if (entry.isDirectory()) {
        visit(absolute);
      } else if (entry.name === "spec.md" && directory !== specsRoot &&
        (entry.isFile() || entry.isSymbolicLink() && regularSpecLink(root, absolute))) {
        const id = path.relative(specsRoot, directory).split(path.sep).join("/");
        files.push({ id, file: absolute });
      }
    }
  };
  visit(specsRoot);
  return files;
}

function regularSpecLink(root: string, file: string) {
  try {
    if (!statSync(file).isFile()) return false;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
    throw error;
  }
  assertWithinProject(root, file);
  return true;
}

function readSpecSource(root: string, file: string) {
  if (lstatSync(file).isSymbolicLink()) assertWithinProject(root, file);
  return readFileSync(file);
}

function assertWithinProject(root: string, file: string) {
  const relative = path.relative(realpathSync(root), realpathSync(file));
  if (relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error(`OpenSpec Spec link leaves the project: ${file}`);
  }
}

function specSourceSnapshot(root: string, specsRoot: string) {
  return currentSpecFiles(root, specsRoot).map(({ id, file }) => ({
    id,
    digest: sha(readSpecSource(root, file)),
  }));
}

function sameSnapshot(left: readonly { id: string; digest: string }[], right: readonly { id: string; digest: string }[]) {
  return left.length === right.length && left.every((item, index) =>
    item.id === right[index]?.id && item.digest === right[index]?.digest);
}

function decodeSpecEnvelope(value: unknown): SpecEnvelope {
  if (!isRecord(value) || typeof value.id !== "string" ||
      typeof value.requirementCount !== "number" ||
      !Number.isSafeInteger(value.requirementCount) || value.requirementCount < 0 ||
      !Array.isArray(value.requirements)) {
    throw new Error("OpenSpec show --type spec returned an unsupported JSON shape");
  }
  return {
    id: value.id,
    requirementCount: value.requirementCount,
    requirements: value.requirements.map(decodeRequirement),
  };
}

function decodeChangeEnvelope(value: unknown): ChangeEnvelope {
  if (!isRecord(value) || typeof value.id !== "string" ||
      typeof value.deltaCount !== "number" ||
      !Number.isSafeInteger(value.deltaCount) || value.deltaCount < 0 ||
      !Array.isArray(value.deltas)) {
    throw new Error("OpenSpec show returned an unsupported Change JSON shape");
  }
  const deltas = value.deltas.map(delta => {
    if (!isRecord(delta) || typeof delta.spec !== "string" || typeof delta.operation !== "string" ||
        !["ADDED", "MODIFIED", "REMOVED", "RENAMED"].includes(delta.operation as string)) {
      throw new Error("OpenSpec show returned an unsupported Change delta shape");
    }
    if (delta.requirements !== undefined && !Array.isArray(delta.requirements)) {
      throw new Error("OpenSpec show returned an unsupported Change Requirements shape");
    }
    const requirement = delta.requirement === undefined
      ? undefined
      : decodeRequirement(delta.requirement);
    const requirements = delta.requirements === undefined
      ? undefined
      : delta.requirements.map(decodeRequirement);
    return {
      spec: delta.spec,
      operation: delta.operation as ChangeEnvelope["deltas"][number]["operation"],
      ...(requirement ? { requirement } : {}),
      ...(requirements ? { requirements } : {}),
    };
  });
  return {
    id: value.id,
    deltaCount: value.deltaCount,
    deltas,
  };
}

function decodeRequirement(value: unknown): RequirementEnvelope {
  if (!isRecord(value) || typeof value.name !== "string" || typeof value.text !== "string" ||
      !Array.isArray(value.scenarios)) {
    throw new Error("OpenSpec show returned an unsupported Requirement JSON shape");
  }
  return {
    name: value.name,
    text: value.text,
    scenarios: value.scenarios.map(decodeScenario),
  };
}

function decodeScenario(value: unknown) {
  if (!isRecord(value) || typeof value.name !== "string" || typeof value.rawText !== "string") {
    throw new Error("OpenSpec show returned an unsupported Scenario JSON shape");
  }
  return { name: value.name, rawText: value.rawText };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function runOpenSpec<T>(
  root: string,
  identity: ManagedOpenSpecRuntimeIdentity,
  args: string[],
  decode: (value: unknown) => T,
): T {
  const isolated = mkdtempSync(path.join(tmpdir(), "sdable-quality-openspec-"));
  const directories = Object.fromEntries(
    ["config", "data", "cache", "state", "home", "tmp"].map((name) => {
      const directory = path.join(isolated, name);
      mkdirSync(directory);
      return [name, directory];
    }),
  ) as Record<string, string>;
  const remove = /^(?:OPENSPEC_|NODE_|NPM_CONFIG_|GIT_)/i;
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => !remove.test(key)),
  ) as NodeJS.ProcessEnv;
  Object.assign(env, {
    PATH: [path.dirname(process.execPath), "/usr/bin", "/bin"].join(path.delimiter),
    HOME: directories.home,
    USERPROFILE: directories.home,
    XDG_CONFIG_HOME: directories.config,
    XDG_DATA_HOME: directories.data,
    XDG_CACHE_HOME: directories.cache,
    XDG_STATE_HOME: directories.state,
    APPDATA: directories.config,
    LOCALAPPDATA: directories.data,
    TMPDIR: directories.tmp,
    TEMP: directories.tmp,
    TMP: directories.tmp,
    OPENSPEC_TELEMETRY: "0",
    OPENSPEC_NO_UPDATE_CHECK: "1",
    DO_NOT_TRACK: "1",
    NO_COLOR: "1",
  });
  try {
    const result = spawnSync(process.execPath, [identity.cli, ...args], {
      cwd: root,
      env,
      encoding: "utf8",
      maxBuffer: 32 * 1024 * 1024,
      timeout: 120_000,
    });
    if (result.error) throw result.error;
    const stdout = result.stdout.trim();
    let value: unknown;
    try {
      value = JSON.parse(stdout) as unknown;
    } catch (error) {
      throw new Error(
        `OpenSpec ${args[0]} failed (${result.status}): ${result.stderr.trim() || stdout}`,
        { cause: error },
      );
    }
    if (result.status !== 0) {
      if (isRecord(value) && isRecord(value.root)) assertReportedRoot(value, root);
      throw new OpenSpecProjectionCommandError(
        args[0] ?? "command",
        result.status,
        commandIssues(value),
        `OpenSpec ${args[0]} failed (${result.status}): ${result.stderr.trim() || stdout}`,
      );
    }
    assertReportedRoot(value, root);
    return decode(value);
  } finally {
    rmSync(isolated, { recursive: true, force: true });
  }
}

function openSpecRuntime(environment: NodeJS.ProcessEnv) {
  return inspectManagedOpenSpecRuntime(
    resolveOpenSpecMaterialRoot(repositoryRoot, environment),
  );
}

function assertReportedRoot(value: unknown, root: string) {
  if (!isRecord(value) || !isRecord(value.root) || typeof value.root.path !== "string") {
    throw new Error("OpenSpec JSON result did not report its project root");
  }
  if (realpathSync(value.root.path) !== realpathSync(root)) {
    throw new Error(`OpenSpec selected a different project root: ${value.root.path}`);
  }
}

function commandIssues(value: unknown): readonly unknown[] {
  if (!isRecord(value)) return [];
  if (Array.isArray(value.status)) return value.status;
  if (Array.isArray(value.issues)) return value.issues;
  if (!Array.isArray(value.items)) return [];
  return value.items.flatMap(item =>
    isRecord(item) && Array.isArray(item.issues) ? item.issues : [],
  );
}

function cacheKey(identity: ManagedOpenSpecRuntimeIdentity, sourceDigest: string, context: string, spec: string) {
  return [identity.version, identity.cli, identity.digest, parserVersion, sourceDigest, context, spec].join(":");
}

function remember(key: string, requirements: readonly ProjectedRequirement[]) {
  projectionCache.set(key, Object.freeze(requirements));
  while (projectionCache.size > cacheCapacity) {
    const oldest = projectionCache.keys().next().value;
    if (oldest === undefined) break;
    projectionCache.delete(oldest);
  }
}

function freezeRequirements(requirements: ProjectedRequirement[]) {
  for (const requirement of requirements) {
    for (const scenario of requirement.scenarios) Object.freeze(scenario);
    Object.freeze(requirement.scenarios);
    Object.freeze(requirement);
  }
  return Object.freeze(requirements);
}

function sha(value: Buffer) {
  return createHash("sha256").update(value).digest("hex");
}

function contextDigest(root: string) {
  const digest = createHash("sha256").update("sdable-openspec-context-v1\0");
  const openspec = path.join(root, "openspec");
  assertProjectDirectory(root, "openspec", "OpenSpec root");
  for (const name of ["config.yaml", "config.yml"]) {
    const file = path.join(openspec, name);
    if (!followedPathExists(file)) continue;
    if (!statSync(file).isFile()) {
      throw new Error(`OpenSpec config path must be a file: ${file}`);
    }
    digest.update(name).update("\0").update(readFileSync(file));
  }
  const visit = (directory: string, relative: string, active = new Set<string>()) => {
    const canonical = realpathSync(directory);
    if (active.has(canonical)) {
      throw new Error(`OpenSpec projection context contains a directory cycle at ${directory}`);
    }
    active.add(canonical);
    for (const entry of readdirSync(directory, { withFileTypes: true })
      .sort((a, b) => a.name < b.name ? -1 : a.name > b.name ? 1 : 0)) {
      const child = path.join(directory, entry.name);
      const childRelative = path.join(relative, entry.name);
      const metadata = statSync(child);
      if (metadata.isDirectory()) visit(child, childRelative, active);
      else if (metadata.isFile()) digest.update(childRelative).update("\0").update(readFileSync(child));
    }
    active.delete(canonical);
  };
  const schemasRoot = path.join(openspec, "schemas");
  if (followedPathExists(schemasRoot) && !statSync(schemasRoot).isDirectory()) {
    throw new Error(`OpenSpec schema root must be a directory: ${schemasRoot}`);
  }
  if (followedPathExists(schemasRoot)) visit(schemasRoot, "schemas");
  return digest.digest("hex");
}

function pathEntryExists(file: string) {
  try {
    lstatSync(file);
    return true;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
    throw error;
  }
}

function followedPathExists(file: string) {
  try {
    statSync(file);
    return true;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
    throw error;
  }
}

function assertProjectDirectory(root: string, relative: string, label: string) {
  const directory = path.join(root, relative);
  if (!pathEntryExists(directory)) return;
  if (!lstatSync(directory).isDirectory()) {
    throw new Error(`${label} must be a regular directory: ${directory}`);
  }
}
