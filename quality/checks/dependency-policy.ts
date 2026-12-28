import path from "node:path";
import { scopes } from "../config/dependency-scopes.ts";

export const core = "crates/sdable-core";
export const host = "apps/desktop/host";
export const desktop = "apps/desktop";

// Git paths and scope keys always use '/', including on Windows.
export function repositoryPath(root: string, target: string) {
  return path.relative(root, target).split(path.sep).join("/");
}

export function within(file: string, root: string) {
  return file === root || file.startsWith(root + "/");
}

export function scope(owner: string, file: string) {
  if (Object.hasOwn(scopes, file)) return file;
  const local = file.slice(owner.length + 1).replace(/\.[^./]+$/, "");
  const preview = owner === "previews/tauri" || owner === "previews/web";
  const prefix = preview ? owner.slice("previews/".length) : owner === core ? "core" : owner === host ? "host" : owner === desktop ? "ui" : undefined;
  if (!prefix || !local.startsWith("src/")) return owner;
  const parts = local.slice(4).split("/");
  // An unregistered isolation module must not silently inherit ordinary Web privileges.
  if (prefix === "web" && parts[0]?.startsWith("isolated-")) return "web/" + parts[0];
  const minimum = preview ? 0 : prefix === "ui" && parts[0] === "features" ? 2 : 1;
  while (parts.length > minimum) {
    const id = prefix + "/" + parts.join("/");
    if (Object.hasOwn(scopes, id)) return id;
    parts.pop();
  }
  if (preview) return owner;
  return prefix + "/" + parts.join("/");
}

const owners = Object.keys(scopes)
  .filter(key => !/^(core|host|ui|tauri|web)\//.test(key))
  .sort((a, b) => b.length - a.length);

export class Boundary {
  issues = new Set<string>();

  check(file: string, source: string, target: string, dependency: string) {
    const rule = scopes[source];
    if (!rule) this.unknown(file, source);
    if (source === target) return;
    const destination = scopes[target];
    if (!rule || !destination || rule[0] < destination[0] || !rule.slice(1).includes(target)) {
      this.issues.add(`${file}: ${source} -> ${target} via ${dependency}`);
    }
  }

  unknown(file: string, id: string) {
    this.issues.add(`${file}: unclassified scope ${id} in quality/config/dependency-scopes.ts`);
  }

  register(file: string, owner: string, id = scope(owner, file)) {
    if (!scopes[id]) this.unknown(file, id);
    return id;
  }

  file(root: string, file: string, owner: string, target: string, dependency: string) {
    const relative = repositoryPath(root, target);
    if (!relative && [desktop, "tooling/build"].includes(owner)) return;
    const resolved = owners.find(key => within(relative, key)) ?? relative;
    this.check(file, scope(owner, file), scope(resolved, relative), dependency);
  }
}
