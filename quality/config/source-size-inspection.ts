import { access, readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { sourceSizePolicy, type SourceSizePolicy, type SourceSizeException } from "./source-size-policy.ts";

function normalizedPolicyPath(file: string) {
  return file.split(path.sep).join("/");
}

async function sourceFiles(directory: string, extensions: Set<string>, ignoredDirectories: Set<string>): Promise<string[]> {
  const entries = await readdir(directory, { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    if (entry.isDirectory() && ignoredDirectories.has(entry.name)) continue;
    const absolute = path.join(directory, entry.name);
    if (entry.isDirectory()) files.push(...await sourceFiles(absolute, extensions, ignoredDirectories));
    else if (entry.isFile() && extensions.has(path.extname(entry.name))) files.push(absolute);
  }
  return files;
}

export async function checkSourceSize(root: string, policy: SourceSizePolicy = sourceSizePolicy) {
  const extensions = new Set(policy.sourceExtensions);
  const ignoredDirectories = new Set(policy.ignoredDirectories);
  const validators = new Set(policy.validators);
  const additional = new Set(policy.additionalSourceFiles ?? []);
  const exceptionByPath = new Map<string, SourceSizeException>();

  for (const exception of policy.exceptions) {
    const normalized = path.posix.normalize(exception.path);
    if (
      normalized !== exception.path
      || path.isAbsolute(exception.path)
      || normalized === ".."
      || normalized.startsWith("../")
    ) {
      throw new Error(`Source-size exception must use a normalized repository-relative path: ${exception.path}`);
    }
    if (exceptionByPath.has(exception.path)) {
      throw new Error(`Duplicate source-size exception: ${exception.path}`);
    }
    if (!extensions.has(path.extname(exception.path)) && !additional.has(exception.path)) {
      throw new Error(`Source-size exception is not a checked source file: ${exception.path}`);
    }
    if (!Number.isInteger(exception.maximumLines) || exception.maximumLines <= policy.defaultMaximumLines) {
      throw new Error(`Source-size exception must have a finite limit above the default: ${exception.path}`);
    }
    if (!exception.kind || !exception.reason || !validators.has(exception.validator)) {
      throw new Error(`Source-size exception is missing a recognized contract: ${exception.path}`);
    }
    await access(path.join(root, exception.path));
    exceptionByPath.set(exception.path, exception);
  }

  const oversized = [];
  const forbiddenIncludes: { file: string; line: number }[] = [];
  const discovered = new Set(await sourceFiles(root, extensions, ignoredDirectories));
  for (const file of additional) {
    if (!exceptionByPath.has(file)) throw new Error(`Additional declaration requires a finite registered exception: ${file}`);
    discovered.add(path.join(root, file));
  }
  const declarationByFile = new Map<string, { maximumLines: number; kind: string }>();
  for (const declaration of policy.declarationFiles ?? []) {
    const normalized = path.posix.normalize(declaration.path);
    if (!validators.has(declaration.validator) || !Number.isInteger(declaration.maximumLines) || declaration.maximumLines <= 0 || normalized !== declaration.path || path.isAbsolute(declaration.path) || normalized === ".." || normalized.startsWith("../")) {
      throw new Error(`Invalid declaration file: ${declaration.path}`);
    }
    const file = path.join(root, declaration.path);
    await access(file);
    discovered.add(file);
    declarationByFile.set(file, declaration);
  }
  for (const declaration of policy.declarationDirectories ?? []) {
    if (!validators.has(declaration.validator) || !Number.isInteger(declaration.maximumLines) || declaration.maximumLines < policy.defaultMaximumLines || path.posix.normalize(declaration.path) !== declaration.path || path.isAbsolute(declaration.path) || declaration.path.startsWith("../")) throw new Error(`Invalid declaration directory: ${declaration.path}`);
    const folder = path.join(root, declaration.path);
    for (const entry of await readdir(folder, { withFileTypes: true })) {
      if (!entry.isFile() || !/^[a-f0-9]{64}\.json$/.test(entry.name)) throw new Error(`Invalid catalog declaration: ${declaration.path}/${entry.name}`);
      const file = path.join(folder, entry.name); discovered.add(file); declarationByFile.set(file, declaration);
    }
  }
  for (const file of discovered) {
    const relative = normalizedPolicyPath(path.relative(root, file));
    const exception = exceptionByPath.get(relative) ?? declarationByFile.get(file);
    const maximumLines = exception?.maximumLines ?? policy.defaultMaximumLines;
    const contents = await readFile(file, "utf8");
    const sourceLines = contents === "" ? [] : contents.split(/\r?\n/);
    const lines = sourceLines.length;
    if (path.extname(file) === ".rs") {
      sourceLines.forEach((line, index) => {
        if (/^\s*include!\s*\(/.test(line)) {
          forbiddenIncludes.push({ file: relative, line: index + 1 });
        }
      });
    }
    if (lines > maximumLines) {
      oversized.push({ file: relative, lines, maximumLines, kind: exception?.kind });
    }
  }
  oversized.sort((left, right) => right.lines - left.lines || left.file.localeCompare(right.file));
  forbiddenIncludes.sort((left, right) => left.file.localeCompare(right.file) || left.line - right.line);
  return { oversized, forbiddenIncludes, exceptions: [...exceptionByPath.values()] };
}
