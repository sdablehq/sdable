import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, relative, resolve, sep } from "node:path";

export interface NativeTarget { kind: "cargo" | "swift"; manifest: string; target?: string }
export interface NativeProduct { id: string; root: string; nativeTargets: NativeTarget[] }

interface CargoPackage { id: string; manifest_path: string; targets: { name: string }[] }
interface CargoMetadata {
  packages: CargoPackage[];
  resolve: { nodes: { id: string; dependencies: string[] }[] } | null;
}

function inside(path: string, directory: string): boolean {
  return path === directory || path.startsWith(`${directory}${sep}`);
}

function command(root: string, program: string, args: string[]): string {
  const result = spawnSync(program, args, { cwd: root, encoding: "utf8", maxBuffer: 32 * 1024 * 1024 });
  if (result.error || result.status !== 0) {
    throw new Error(`${program} ${args.join(" ")} failed: ${result.stderr || result.error}`);
  }
  return result.stdout;
}

export function nativeOwners(root: string, products: NativeProduct[]): Map<string, Set<string>> {
  const ownership = new Map<string, Set<string>>();
  const cargoTargets = products.flatMap(product => product.nativeTargets.filter(target => target.kind === "cargo").map(target => ({ product, target })));
  if (cargoTargets.length) {
    const metadata = JSON.parse(command(root, "cargo", ["metadata", "--format-version", "1", "--locked", "--offline"])) as CargoMetadata;
    if (!metadata.resolve) throw new Error("Cargo metadata did not provide resolved dependencies");
    const packages = new Map(metadata.packages.map(pkg => [pkg.id, pkg]));
    const dependencies = new Map(metadata.resolve.nodes.map(node => [node.id, node.dependencies]));
    for (const { product, target } of cargoTargets) {
      const manifest = resolve(root, product.root, target.manifest);
      const owner = metadata.packages.find(pkg => pkg.manifest_path === manifest);
      if (!owner) throw new Error(`${product.id}: Cargo target manifest is not in metadata: ${target.manifest}`);
      if (target.target && !owner.targets.some(item => item.name === target.target)) {
        throw new Error(`${product.id}: Cargo target ${target.target} is absent from ${target.manifest}`);
      }
      const pending = [owner.id];
      const visited = new Set<string>();
      while (pending.length) {
        const id = pending.pop()!;
        if (visited.has(id)) continue;
        visited.add(id);
        const pkg = packages.get(id);
        if (pkg && inside(pkg.manifest_path, root)) {
          const path = relative(root, dirname(pkg.manifest_path)).split(sep).join("/");
          const consumers = ownership.get(path) ?? new Set<string>();
          consumers.add(product.id);
          ownership.set(path, consumers);
        }
        pending.push(...(dependencies.get(id) ?? []));
      }
    }
  }
  for (const product of products) {
    for (const target of product.nativeTargets.filter(item => item.kind === "swift")) {
      const manifest = resolve(root, product.root, target.manifest);
      if (!existsSync(manifest)) throw new Error(`${product.id}: missing Swift manifest ${target.manifest}`);
      const data = JSON.parse(command(root, "swift", ["package", "dump-package", "--package-path", dirname(manifest)])) as { targets?: { name: string }[] };
      if (!Array.isArray(data.targets) || (target.target && !data.targets.some(item => item.name === target.target))) {
        throw new Error(`${product.id}: Swift target ${target.target ?? "<any>"} is absent from ${target.manifest}`);
      }
      const path = relative(root, dirname(manifest)).split(sep).join("/");
      const consumers = ownership.get(path) ?? new Set<string>();
      consumers.add(product.id);
      ownership.set(path, consumers);
    }
  }
  return ownership;
}
