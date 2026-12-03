import { readFileSync, realpathSync } from "node:fs";
import { resolve, sep } from "node:path";
export {
  inspectManagedOpenSpecRuntime,
  type ManagedOpenSpecRuntimeIdentity,
} from "../../tooling/build/src/openspec-runtime.ts";

export const productDescriptorEnv = "SDABLE_TEST_PRODUCT_DESCRIPTORS";

export function resolveOpenSpecMaterialRoot(root: string, environment: NodeJS.ProcessEnv = process.env): string {
  const frozen = environment.SDABLE_TEST_FROZEN_SOURCE;
  if (frozen && environment.SDABLE_TEST_OPENSPEC_ROOT) {
    throw new Error("Frozen execution requires openspec-runtime material descriptor");
  }
  const explicit = environment.SDABLE_TEST_OPENSPEC_ROOT;
  if (explicit) return resolve(root, explicit);

  const encoded = environment[productDescriptorEnv];
  if (!encoded) {
    if (frozen) throw new Error("Frozen execution requires openspec-runtime material descriptor");
    return resolve(root, "apps/desktop/.runtime/openspec");
  }

  const descriptors = JSON.parse(encoded) as Record<string, unknown>;
  const descriptorPath = descriptors["openspec-runtime"];
  if (typeof descriptorPath !== "string") {
    if (frozen) throw new Error("Frozen execution requires openspec-runtime material descriptor");
    return resolve(root, "apps/desktop/.runtime/openspec");
  }
  const materialRoot = frozen ? resolve(frozen) : resolve(root);
  const descriptorFile = resolve(materialRoot, descriptorPath);
  if (frozen) assertWithinFrozenMaterial(frozen, descriptorFile);
  const descriptor = JSON.parse(readFileSync(descriptorFile, "utf8")) as {
    paths?: { openspec?: unknown };
  };
  if (typeof descriptor.paths?.openspec !== "string") {
    throw new Error("OpenSpec material descriptor has no runtime path");
  }
  const runtime = resolve(materialRoot, descriptor.paths.openspec);
  if (frozen) assertWithinFrozenMaterial(frozen, runtime);
  return runtime;
}

function assertWithinFrozenMaterial(frozenRoot: string, path: string) {
  const root = realpathSync(frozenRoot);
  const target = realpathSync(path);
  if (target !== root && !target.startsWith(`${root}${sep}`)) {
    throw new Error(`Frozen OpenSpec material escapes ${root}: ${target}`);
  }
}
