import type { TestProject } from "vitest/node";
import { repositoryRoot } from "../config/test-paths.ts";
import { prepareProduct, productEnvironment } from "../material-inputs/product-materials.ts";
import {
  inspectManagedOpenSpecRuntime,
  productDescriptorEnv,
  resolveOpenSpecMaterialRoot,
} from "../material-inputs/runtime-material.ts";

declare module "vitest" { interface ProvidedContext { openspecCli: string } }

export default async function setup(project: TestProject) {
  let environment = process.env;
  if (!environment.SDABLE_TEST_FROZEN_SOURCE && !environment[productDescriptorEnv]) {
    const prepared = await prepareProduct(repositoryRoot, "openspec-runtime");
    environment = productEnvironment(repositoryRoot, prepared.descriptorPath, "openspec-runtime", environment);
  }
  const runtime = resolveOpenSpecMaterialRoot(repositoryRoot, environment);
  const identity = inspectManagedOpenSpecRuntime(runtime);
  project.provide("openspecCli", identity.cli);
}
