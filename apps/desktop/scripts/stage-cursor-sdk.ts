import { cp, mkdir, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const productRoot = fileURLToPath(new URL("..", import.meta.url));
const runtimeRoot = join(productRoot, ".runtime");
const targetRoot = join(runtimeRoot, "cursor-sdk");

async function packageDirectory(specifier: string, requiring: string): Promise<string | undefined> {
  try {
    const require = createRequire(requiring);
    const resolved = require.resolve(specifier);
    const marker = "/node_modules/";
    const index = resolved.lastIndexOf(marker);
    if (index < 0) return undefined;
    const root = resolved.slice(0, index + marker.length);
    const candidate = join(root, specifier);
    if ((await stat(candidate).catch(() => undefined))?.isDirectory()) return candidate;
  } catch {
    return undefined;
  }
  return undefined;
}

// pnpm may leave a backup shim next to the real binary. Its script can
// contain absolute paths from the build machine and has no runtime role.
function runtimeFile(path: string): boolean {
  return basename(dirname(path)) !== ".bin" || !basename(path).startsWith(".ignored_");
}

async function copyPackage(specifier: string, requiring: string, destinationName: string): Promise<boolean> {
  const source = await packageDirectory(specifier, requiring);
  if (!source) return false;
  const destination = join(targetRoot, "node_modules", destinationName);
  await rm(destination, { recursive: true, force: true });
  await mkdir(dirname(destination), { recursive: true });
  await cp(source, destination, { recursive: true, dereference: true, filter: runtimeFile });
  return true;
}

/** Stage the exact local SDK packages the Cursor bridge imports at runtime. */
export async function stageCursorSdk(): Promise<void> {
  const requiring = join(productRoot, "package.json");
  const sdk = await packageDirectory("@cursor/sdk", requiring);
  if (!sdk) {
    throw new Error(
      "The Cursor SDK is not installed; run pnpm install before building the application runtime",
    );
  }
  await rm(targetRoot, { recursive: true, force: true });
  await mkdir(targetRoot, { recursive: true });
  await copyPackage("@cursor/sdk", requiring, "@cursor/sdk");
  if (!(await copyPackage("zod", requiring, "zod"))) {
    throw new Error("The Cursor SDK requires the workspace zod package to be installed");
  }
  const scopeDirectory = dirname(sdk);
  for (const entry of await readdir(scopeDirectory).catch(() => [])) {
    if (!entry.startsWith("sdk-")) continue;
    const source = join(scopeDirectory, entry);
    if (!(await stat(source).catch(() => undefined))?.isDirectory()) continue;
    const destination = join(targetRoot, "node_modules", "@cursor", entry);
    await rm(destination, { recursive: true, force: true });
    await mkdir(dirname(destination), { recursive: true });
    await cp(source, destination, { recursive: true, dereference: true, filter: runtimeFile });
  }
  const manifest = JSON.parse(await readFile(join(targetRoot, "node_modules", "@cursor", "sdk", "package.json"), "utf8"));
  if (typeof manifest.version !== "string" || manifest.version.length === 0) {
    throw new Error("The staged Cursor SDK package has no version");
  }
  const staged = await stat(join(targetRoot, "node_modules", "@cursor", "sdk", "dist", "esm", "index.js"));
  if (!staged.isFile()) {
    throw new Error("The staged Cursor SDK is missing its ESM entry");
  }
  await writeFile(
    join(targetRoot, "manifest.json"),
    `${JSON.stringify({ package: "@cursor/sdk", version: manifest.version }, null, 2)}\n`,
  );
}
