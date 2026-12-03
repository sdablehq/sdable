import { realpath } from "node:fs/promises";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";

interface Tree { readonly inventory: Map<string, unknown>; }
interface Arborist {
  readonly virtualTree: Tree;
  readonly idealTree: Tree;
  loadVirtual(): Promise<unknown>;
  buildIdealTree(): Promise<unknown>;
  reify(options?: Record<string, unknown>): Promise<unknown>;
}
export interface SelectedNpm {
  readonly Arborist: new (options: Record<string, unknown>) => Arborist;
  readonly pacote: { manifest(spec: string, options: Record<string, unknown>): Promise<unknown> };
  readonly validateLockfile: (virtual: Map<string, unknown>, ideal: Map<string, unknown>) => readonly string[];
}
export async function loadSelectedNpm(npmPath: string): Promise<SelectedNpm> {
  const executable = await realpath(npmPath);
  const load = createRequire(executable);
  const npmRoot = dirname(load.resolve("npm/package.json"));
  return {
    Arborist: load("@npmcli/arborist") as SelectedNpm["Arborist"],
    pacote: load("pacote") as SelectedNpm["pacote"],
    validateLockfile: load(join(npmRoot, "lib/utils/validate-lockfile.js")) as SelectedNpm["validateLockfile"],
  };
}

export class RegistryPackumentCache extends Map<string, Promise<unknown>> {
  readonly #read: (url: string) => Promise<unknown>;
  readonly #pending = new Map<string, Promise<unknown>>();
  constructor(read: (url: string) => Promise<unknown>) { super(); this.#read = read; }
  override has(key: string): boolean {
    if (!/^(full|corgi):https?:\/\//.test(key)) throw new Error("Configured Registry metadata cache key is invalid");
    return true;
  }
  override get(key: string): Promise<unknown> {
    this.has(key);
    const url = key.replace(/^(full|corgi):/, "");
    let pending = this.#pending.get(url);
    if (!pending) { pending = this.#read(url); this.#pending.set(url, pending); }
    return pending;
  }
}
