import { repositoryRoot } from "../config/test-paths.ts";
import type { TestProject } from "vitest/node";
import { ensureChromium } from "../material-inputs/browser-chromium.ts";
import type { BrowserMaterial } from "../material-inputs/browser-chromium.ts";

declare module "vitest" { interface ProvidedContext { browserMaterial: BrowserMaterial } }

export default async function setup(project: TestProject) {
  project.provide("browserMaterial", await ensureChromium(repositoryRoot));
}
