import { readFileSync } from "node:fs";
import path from "node:path";
import { parseSync, Visitor, type ESTree } from "vite";
import { isJsTestFile } from "../tools/test-source-paths.ts";
import { Boundary, desktop, within } from "./dependency-policy.ts";

export function imports(file: string, source: string, platformRead?: (name: string) => void) {
  const parsed = parseSync(file, source);
  if (parsed.errors.length) throw new Error(`${file}: ${parsed.errors.map(error => error.message).join(", ")}`);
  const dependencies = new Set<string>();
  function add(node: ESTree.Node | null | undefined) {
    if (node?.type === "Literal" && typeof node.value === "string") dependencies.add(node.value);
    if (node?.type === "TemplateLiteral" && !node.expressions.length) dependencies.add(node.quasis[0]!.value.cooked!);
  }
  new Visitor({
    MemberExpression(node) {
      if (!platformRead || node.object.type !== "Identifier") return;
      const property = !node.computed && node.property.type === "Identifier" ? node.property.name
        : node.computed && node.property.type === "Literal" ? node.property.value : undefined;
      if (typeof property !== "string") return;
      const name = node.object.name + "." + property;
      if (["navigator.platform", "navigator.userAgent", "navigator.userAgentData", "process.platform"].includes(name)) platformRead(name);
    },
    ImportDeclaration: node => add(node.source),
    ExportNamedDeclaration: node => add(node.source),
    ExportAllDeclaration: node => add(node.source),
    TSImportType: node => add(node.source),
    TSExternalModuleReference: node => add(node.expression),
    ImportExpression: node => add(node.source),
    CallExpression(node) {
      const callee = node.callee;
      if (callee.type === "Identifier" && callee.name === "require") add(node.arguments[0]);
      if (callee.type === "MemberExpression" && callee.object.type === "Identifier" && callee.object.name === "require"
        && callee.property.type === "Identifier" && callee.property.name === "resolve") add(node.arguments[0]);
    },
    NewExpression(node) {
      if (node.callee.type === "Identifier" && node.callee.name === "URL" && node.arguments[1]?.type === "MemberExpression"
        && node.arguments[1].object.type === "MetaProperty") add(node.arguments[0]);
    },
  }).visit(parsed.program);
  return dependencies;
}

interface Manifest {
  name: string;
  dependencies?: Record<string, string>;
  devDependencies?: Record<string, string>;
  peerDependencies?: Record<string, string>;
  optionalDependencies?: Record<string, string>;
  sdableDelivery?: { nativeTargets?: { manifest: string; target?: string }[] };
}

export function typescriptBoundary(root: string, files: readonly string[]) {
  const guard = new Boundary();
  const names = new Map<string, string>([["@desktop", desktop], ["@sdable/desktop", desktop]]);
  const packages = new Map<string, Manifest>();
  for (const file of files) {
    if (!file.endsWith("/package.json") || file === "apps/desktop/resources/openspec/package.json" || within(file, "quality")) continue;
    const owner = path.dirname(file);
    const pkg: Manifest = JSON.parse(readFileSync(path.join(root, file), "utf8"));
    guard.register(file, owner);
    names.set(pkg.name, owner);
    packages.set(owner, pkg);
  }
  for (const [owner, pkg] of packages) {
    const file = owner + "/package.json";
    for (const dependencies of [pkg.dependencies, pkg.devDependencies, pkg.peerDependencies, pkg.optionalDependencies]) {
      for (const [name, version] of Object.entries(dependencies ?? {})) {
        const alias = /^(?:workspace|npm):(@[^/]+\/[^@]+|[^@]+)@/.exec(version)?.[1];
        const target = names.get(alias ?? name);
        if (target) guard.check(file, owner, target, name + " " + version);
        else if (/^(file|link|workspace):\./.test(version)) {
          guard.file(root, file, owner, path.resolve(root, owner, version.slice(version.indexOf(":") + 1)), version);
        } else if (version.startsWith("workspace:") || name.startsWith("@sdable/")) {
          guard.issues.add(`${file}: unknown workspace dependency ${name} ${version}`);
        }
      }
    }
    for (const { manifest, target } of pkg.sdableDelivery?.nativeTargets ?? []) {
      guard.file(root, file, owner, path.resolve(root, owner, manifest), target ? `${manifest}#${target}` : manifest);
    }
  }
  const owners = ["scripts", ...packages.keys()].sort((a, b) => b.length - a.length);
  for (const file of files) {
    if (isJsTestFile(file) || within(file, "third-party")) continue;
    const owner = owners.find(key => within(file, key));
    if (!owner) {
      if (within(file, "packages") && /\.[cm]?[jt]sx?$/.test(file)) guard.issues.add(`${file}: missing package.json`);
      continue;
    }
    if (within(file, "apps/desktop/src/features")) guard.register(file, owner);
    if (/^tsconfig(?:\..+)?\.json$/.test(path.basename(file))) {
      const config: {
        references?: { path: string }[];
        compilerOptions?: { baseUrl?: string; paths?: Record<string, string[]> };
      } = JSON.parse(readFileSync(path.join(root, file), "utf8"));
      const dir = path.dirname(path.join(root, file));
      for (const ref of config.references ?? []) guard.file(root, file, owner, path.resolve(dir, ref.path), ref.path);
      for (const [alias, targets] of Object.entries(config.compilerOptions?.paths ?? {})) {
        for (const target of targets) {
          guard.file(root, file, owner, path.resolve(dir, config.compilerOptions?.baseUrl ?? ".", target), alias + " -> " + target);
        }
      }
    }
    if (!/\.[cm]?[jt]sx?$/.test(file)) continue;
    const source = guard.register(file, owner);
    const feature = within(source, "ui/features");
    const reportPlatform = (name: string) => guard.issues.add(file + ": direct platform access in " + source + " via " + name);
    for (const specifier of imports(file, readFileSync(path.join(root, file), "utf8"), feature ? reportPlatform : undefined)) {
      const request = specifier.split(/[?#]/)[0]!;
      if (feature && ["node:os", "os", "child_process", "node:child_process", "@tauri-apps/plugin-os"].includes(request)) reportPlatform(request);
      if (request.startsWith(".") || request.startsWith("/")) {
        guard.file(root, file, owner, path.resolve(root, path.dirname(file), request), specifier);
        continue;
      }
      const name = request.split("/").slice(0, request.startsWith("@") && !request.startsWith("@desktop/") ? 2 : 1).join("/");
      const target = names.get(name);
      if (name === "@desktop") guard.file(root, file, owner, path.resolve(root, desktop, "src", request.slice(name.length + 1)), specifier);
      else if (target) guard.check(file, source, target, specifier);
      else if (request.startsWith("@sdable/")) guard.issues.add(`${file}: unknown workspace import ${specifier}`);
    }
  }
  return [...guard.issues];
}
