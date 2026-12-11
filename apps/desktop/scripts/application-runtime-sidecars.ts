import { build } from "esbuild";
import { basename, join, resolve } from "node:path";
import { withBuildOwner, writeBuildFileIfChanged } from "../../../tooling/build/src/build-cache.ts";

const allSidecars = {
  "sdable-acp-bridge": "sidecars/acp/sdable-acp-bridge.ts",
  "sdable-cursor-sdk": "sidecars/cursor-sdk/sdable-cursor-sdk.ts",
  "sdable-mcp-host": "sidecars/mcp/sdable-mcp-host.ts",
  "sdable-npm-registry": "sidecars/npm/registry-closure-cli.ts",
} as const;
type Sidecar = keyof typeof allSidecars;

const executableSidecars = new Set<Sidecar>(["sdable-cursor-sdk"]);

async function buildSidecars(productRoot: string, selected: readonly Sidecar[]): Promise<Map<Sidecar, Uint8Array>> {
  if (!selected.length || new Set(selected).size !== selected.length) throw new Error("Application runtime sidecar selection is invalid");
  const entryPoints = Object.fromEntries(selected.map(name => [name, allSidecars[name]]));
  const result = await build({
    absWorkingDir: productRoot,
    entryPoints,
    bundle: true,
    platform: "node",
    format: "esm",
    banner: { js: '#!/usr/bin/env node\nimport { createRequire as createRuntimeRequire } from "node:module"; const require = createRuntimeRequire(import.meta.url);' },
    target: "node22",
    outdir: join(productRoot, ".runtime"),
    outExtension: { ".js": ".mjs" },
    write: false,
  });
  const runtimeDirectory = join(productRoot, ".runtime");
  const targets = new Map(selected.map(name => [`${name}.mjs`, join(runtimeDirectory, `${name}.mjs`)]));
  const outputs = new Map<Sidecar, Uint8Array>();
  for (const output of result.outputFiles) {
    const name = basename(output.path);
    const target = targets.get(name);
    const sidecar = name.slice(0, -".mjs".length) as Sidecar;
    if (!target || resolve(output.path) !== target || outputs.has(sidecar) || !selected.includes(sidecar)) {
      throw new Error(`Unexpected app runtime output: ${output.path}`);
    }
    outputs.set(sidecar, output.contents);
  }
  if (outputs.size !== selected.length) throw new Error("Application runtime bundle is incomplete");
  for (const [name, bytes] of outputs) {
    await writeBuildFileIfChanged(join(runtimeDirectory, `${name}.mjs`), bytes, {
      mode: executableSidecars.has(name) ? 0o755 : 0o644,
    });
  }
  return outputs;
}

async function withRuntimeOwner<T>(productRoot: string, body: () => Promise<T>): Promise<T> {
  return withBuildOwner(join(productRoot, ".runtime/.mcp-host-build"), body);
}

export function buildNpmRegistryBundle(productRoot: string): Promise<Uint8Array> {
  return withRuntimeOwner(productRoot, async () => {
    const output = await buildSidecars(productRoot, ["sdable-npm-registry"]);
    return output.get("sdable-npm-registry")!;
  });
}

export function buildApplicationRuntimeSidecars(productRoot: string): Promise<void> {
  return withRuntimeOwner(productRoot, async () => { await buildSidecars(productRoot, Object.keys(allSidecars) as Sidecar[]); });
}
