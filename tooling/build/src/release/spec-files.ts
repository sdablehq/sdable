import { lstatSync, readdirSync, realpathSync, statSync } from "node:fs";
import path from "node:path";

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

export function assertWithinProject(root: string, file: string) {
  const relative = path.relative(realpathSync(root), realpathSync(file));
  if (relative === ".." || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    throw new Error(`OpenSpec Spec link leaves the project: ${file}`);
  }
}

export function pathEntryExists(file: string) {
  try {
    lstatSync(file);
    return true;
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
    throw error;
  }
}

export function assertProjectDirectory(root: string, relative: string, label: string) {
  const directory = path.join(root, relative);
  if (!pathEntryExists(directory)) return;
  if (!lstatSync(directory).isDirectory()) {
    throw new Error(`${label} must be a regular directory: ${directory}`);
  }
}
