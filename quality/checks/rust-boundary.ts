import { execFileSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { scopes } from "../config/dependency-scopes.ts";
import { isRustTestFile } from "../tools/test-source-paths.ts";
import { Boundary, core, host, repositoryPath, scope, within } from "./dependency-policy.ts";

interface Dependency {
  name: string;
  rename: string | null;
  kind: string | null;
  target: string | null;
  path?: string;
}

interface Member {
  name: string;
  manifest_path: string;
  dependencies: Dependency[];
  targets: { name: string; kind: string[]; src_path: string }[];
}

const manifest = fileURLToPath(new URL("./rust-imports/Cargo.toml", import.meta.url));

function rustImports(root: string, files: string[]) {
  const output = execFileSync("cargo", [
    "run", "--quiet", "--offline", "--locked", "--manifest-path", manifest,
  ], { cwd: root, encoding: "utf8", input: JSON.stringify(files), maxBuffer: 32 * 1024 * 1024 });
  return output.split("\n").filter(Boolean).map(line => JSON.parse(line) as [string, string[], string[], string[], boolean]);
}

function resolveSuper(file: string, owner: string, dependency: string) {
  if (!dependency.startsWith("super::")) return dependency;
  const parts = file.slice(owner.length + 1).replace(/^src\//, "").replace(/\.rs$/, "").split("/");
  if (["lib", "main", "mod"].includes(parts.at(-1)!)) parts.pop();
  while (dependency.startsWith("super::")) {
    parts.pop();
    dependency = dependency.slice(7);
  }
  return ["crate", ...parts, dependency].join("::");
}

function moduleId(owner: string, parts: string[]) {
  if (owner !== core && owner !== host) return owner;
  if (!parts[0] || !/^[a-z_]/.test(parts[0])) return scope(owner, owner + "/src/lib.rs");
  const id = scope(owner, owner + "/src/" + parts.join("/"));
  return scopes[id] ? id : scope(owner, owner + "/src/lib.rs");
}

function portableSource(owner: string, file: string) {
  if (owner === core) return true;
  if (owner === host) return [
    "commands/project/project_semantics_registry/project_vision.rs",
    "commands/change/acceptance/acceptance_closing/mod.rs",
    "commands/native_preview.rs",
    "commands/preview_agent_session.rs",
  ].includes(file.slice(host.length + "/src/".length));
  if (owner === "crates/node-runtime-probe") return !within(file, owner + "/src/platform");
  return ["crates/process-control", "crates/agent-transport", "crates/preview-integration-protocol"].includes(owner);
}

export function rustBoundary(root: string, files: readonly string[]) {
  const { packages }: { packages: Member[] } = JSON.parse(execFileSync("cargo", [
    "metadata", "--offline", "--no-deps", "--format-version", "1",
  ], { cwd: root, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 }));
  const guard = new Boundary();
  const owners = new Map<string, string>();
  const names = new Map<string, string>([["sdable_core", core], ["sdable_desktop", host], ["sdable_desktop_lib", host]]);
  for (const member of packages) {
    const owner = repositoryPath(root, path.dirname(member.manifest_path));
    guard.register(owner + "/Cargo.toml", owner);
    owners.set(member.name, owner);
    names.set(member.name.replaceAll("-", "_"), owner);
    for (const target of member.targets) {
      if (target.kind.includes("lib")) names.set(target.name, owner);
      const source = repositoryPath(root, target.src_path);
      if (!target.kind.includes("test") && !within(source, owner)) {
        guard.issues.add(`${owner}/Cargo.toml: external target ${source}`);
      }
    }
  }

  const directories = [...owners.values()].sort((a, b) => b.length - a.length);
  const ownerOf = (file: string) => directories.find(directory => within(file, directory));
  for (const file of files) {
    if (file.endsWith("/Cargo.toml") && !within(file, "quality") && !directories.includes(path.dirname(file))) {
      guard.issues.add(`${file}: missing from Cargo workspace`);
    }
  }

  const aliases = new Map<string, Map<string, string>>();
  for (const member of packages) {
    const owner = owners.get(member.name)!;
    const imports = new Map(names);
    aliases.set(owner, imports);
    for (const dependency of member.dependencies) {
      const target = dependency.path ? repositoryPath(root, dependency.path) : owners.get(dependency.name) ?? names.get(dependency.name.replaceAll("-", "_"));
      if (!target) continue;
      imports.set((dependency.rename ?? dependency.name).replaceAll("-", "_"), target);
      const alias = dependency.rename ? ` as ${dependency.rename}` : "";
      guard.check(owner + "/Cargo.toml", owner, target, `${dependency.kind ?? "normal"} ${dependency.name}${alias} ${dependency.target ?? ""}`.trim());
    }
  }

  const sources = files.filter(file => file.endsWith(".rs") && ownerOf(file) && !isRustTestFile(file));
  for (const [file, paths, includes, modules, platformCfg] of rustImports(root, sources)) {
    const owner = ownerOf(file)!;
    const source = guard.register(file, owner);
    if (file === owner + "/src/lib.rs" || file === owner + "/src/main.rs") {
      for (const module of modules) guard.register(file, owner, scope(owner, owner + "/src/" + module));
    }
    if (portableSource(owner, file)) {
      if (platformCfg) {
        guard.issues.add(file + ": platform cfg outside native adapter in " + source);
      }
      for (const item of paths) {
        if (/^(?:std::os::(?:unix|windows|macos|linux)|libc|windows|windows_sys|objc2)(?:::|$)/.test(item)) {
          guard.issues.add(file + ": native dependency in " + source + " via " + item);
        }
      }
    }
    for (const item of paths) {
      if (owner === host && source !== "host/agents/adapter_process/credentials"
        && /^security_framework(?:_sys)?(?:::|$)/.test(item)) {
        guard.issues.add(file + ": keychain access outside credentials via " + item);
      }
      const processOwner = host + "/src/control_plane/process";
      if (owner === host && file !== processOwner + ".rs" && !within(file, processOwner)
        && /^process_supervisor::(?:suspend|bind_suspended|watch_job|Activation|\*)(?:::|$)/.test(item)) {
        guard.issues.add(file + ": native launch outside control_plane/process via " + item);
      }
      const [first, ...rest] = resolveSuper(file, owner, item).split("::");
      const target = first === "crate" ? owner : aliases.get(owner)!.get(first!);
      if (!target) continue;
      if (target !== owner) guard.check(file, owner, target, item);
      guard.check(file, source, moduleId(target, rest), item);
    }
    for (const include of includes) {
      const manifestPrefix = "$CARGO_MANIFEST_DIR/";
      const resolved = include.startsWith(manifestPrefix)
        ? path.resolve(root, owner, include.slice(manifestPrefix.length))
        : path.resolve(root, path.dirname(file), include);
      const relative = repositoryPath(root, resolved);
      if (owner === host && relative === "packages/preview-contracts/src/native-tools.json"
        && file !== host + "/src/native_preview/capabilities.rs") {
        guard.issues.add(file + ": use native_preview::capabilities::tools for the platform tool catalog");
      }
      if (isRustTestFile(relative) && within(relative, "quality/cases/rust")) continue;
      guard.file(root, file, owner, resolved, include);
    }
  }
  return [...guard.issues];
}
