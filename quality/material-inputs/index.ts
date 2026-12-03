import { readFileSync, mkdirSync } from "node:fs";
import { randomUUID } from "node:crypto";
import { publishBytes } from "@sdable/node-operations/publication";
import type { FrozenMaterial } from "../runner/types.ts";
import { resolve, join } from "node:path";
import type { TestDefinition } from "../catalog/types.ts";
import { prepareChromium, chromiumEnvironment, browserOwner } from "./browser-chromium.ts";
import { errorDiagnostics, type ErrorDiagnostic } from "@sdable/node-operations/error-diagnostics";

import { openSpecRuntimeOwner, prepareProduct, productEnvironment, productDescriptorEnv, type ProductOwner, type PreparedProduct } from './product-materials.ts';

import { prepareTilt, tiltOwner, tiltEnvironment, tiltDescriptorEnv } from './tilt.ts';
export { openSpecRuntimeOwner } from './product-materials.ts';

const descriptionSuffix = "/description.json";
interface InputDescription { owners: Partial<Record<string, { descriptorPath: string }>>; unavailable: Partial<Record<string, ErrorDiagnostic>> }
export interface PreparedMaterialInputs {
  placements: Record<string, string>;
  limitations: string[];
  environmentBindings: import('../runner/types.ts').EnvironmentBinding[];
  roots: string[];
  files: string[];
  unavailable: InputDescription["unavailable"];
}

export async function prepareMaterialInputs(root: string, definitions: Pick<TestDefinition, "materialInputs">[], signal?: AbortSignal): Promise<PreparedMaterialInputs> {
  const selected = new Set<string>([
    openSpecRuntimeOwner,
    ...definitions.flatMap(definition => definition.materialInputs),
  ]);
  const description: InputDescription = { owners: {}, unavailable: {} };
  const roots: string[] = [], files: string[] = [];
  const placements: Record<string, string> = {};
  const limitations: string[] = [];
  const environmentBindings: import('../runner/types.ts').EnvironmentBinding[] = [];
  for (const owner of selected) {
    if (signal?.aborted) throw new DOMException("Material preparation cancelled", "AbortError");
    try {
      const prepared = owner === browserOwner ? await prepareChromium(root, { ...(signal ? { signal } : {}) }) : owner === tiltOwner ? await prepareTilt(root, { ...(signal ? { signal } : {}) }) : await prepareProduct(root, owner as ProductOwner, signal);
      roots.push(...prepared.roots);
      if (owner !== browserOwner && owner !== tiltOwner) { const product = prepared as PreparedProduct; limitations.push(...product.limitations); Object.assign(placements, product.placements); environmentBindings.push(...product.environmentBindings); if (product.environmentBindings.some(binding => binding.kind === "file" || binding.kind === "present")) limitations.push(`${owner}: 工具文件身份可核对；外部安装闭包、认证与远程执行能力未冻结。`); }
      files.push(...(owner !== browserOwner && owner !== tiltOwner ? (prepared as PreparedProduct).files : []), prepared.descriptorPath);
      description.owners[owner] = { descriptorPath: prepared.descriptorPath };
    } catch (error) {
      if (signal?.aborted || error instanceof Error && error.name === "AbortError") throw error;
      description.unavailable[owner] = errorDiagnostics(error);
    }
  }
  const inputDescriptionPath = `.runtime/test-inputs/${randomUUID()}/description.json`;
  mkdirSync(resolve(root, inputDescriptionPath, ".."), { recursive: true });
  publishBytes(join(root, inputDescriptionPath), `${JSON.stringify(description)}\n`, { mode: "createNew" });
  return { limitations, placements, environmentBindings, roots, files: [...files, inputDescriptionPath], unavailable: description.unavailable };
}

export function materialInputEnvironment(material: Pick<FrozenMaterial, "directory"> & Partial<FrozenMaterial>, owners: readonly string[], env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  const root = material.directory;
  let projected: NodeJS.ProcessEnv = { ...env, SDABLE_TEST_FROZEN_SOURCE: resolve(root) };
  delete projected.SDABLE_TEST_BROWSER_DESCRIPTOR;
  delete projected[productDescriptorEnv];
  delete projected[tiltDescriptorEnv];
  delete projected.SDABLE_TEST_OPENSPEC_ROOT;
  for (const name of ["SDABLE_BUILD_CONFIGURATION_FILE", "SDABLE_APPLICATION_CONFIGURATION_FILE", "SDABLE_BUILD_CONFIGURATION_DIGEST"]) delete projected[name];
  delete projected.PLAYWRIGHT_BROWSERS_PATH;
  delete projected.SDABLE_NEXTEST_PATH;
  if (owners.length) {
    const descriptions = (material.artifacts?.runtime ?? []).filter(item => item.path.startsWith(".runtime/test-inputs/") && item.path.endsWith(descriptionSuffix));
    if (descriptions.length !== 1) throw new Error("Frozen execution requires exactly one material input description");
    const description: InputDescription = JSON.parse(readFileSync(join(root, descriptions[0]!.path), "utf8"));
    for (const owner of owners) {
    const input = description.owners[owner];
    if (!input) {
      const diagnostic = description.unavailable[owner];
      if (diagnostic) throw Object.assign(new Error(diagnostic.message), diagnostic);
      throw new Error("Missing frozen material descriptor");
    }
    projected = (owner === browserOwner ? chromiumEnvironment(root, input.descriptorPath, projected) : owner === tiltOwner ? tiltEnvironment(root, input.descriptorPath, projected) : productEnvironment(root, input.descriptorPath, owner as ProductOwner, projected)) as typeof projected;
    }
  }
  return projected;
}
