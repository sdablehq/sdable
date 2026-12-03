import type { SdableTestCatalog } from "./schema.generated.ts";

export type Catalog = SdableTestCatalog;
export type TestDefinition = Catalog["definitions"][number];
export type TestStep = TestDefinition["steps"][number];
export type CoverageBinding = TestDefinition["coverage"][number];
export type ScenarioBinding = Extract<CoverageBinding, { type: "openspec-scenario" }>;
export type TestSet = Catalog["testSets"][number];
export type TestScope = TestSet["scope"];
export type ScenarioBasis = Catalog["scenarioBasis"];
export type ExecutionCapability = TestDefinition["capabilities"][number];

export interface CatalogSnapshot { catalog: Catalog; revision: string }
export interface CatalogRepository {
  loadCatalog(root?: string): CatalogSnapshot;
  saveCatalog(root: string, catalog: unknown, expectedRevision: unknown, options?: { helperPath?: string }): Promise<CatalogSnapshot>;
  validateDefinitions(catalog: unknown, options?: { root?: string }): CatalogDiagnostic[];
  catalogSchema?: unknown;
}

export interface CatalogDiagnostic {
  path: string;
  message: string;
  keyword: string;
}
