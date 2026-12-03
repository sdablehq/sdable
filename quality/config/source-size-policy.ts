import { catalogStoragePolicy } from "../catalog/storage-policy.ts";

export interface SourceSizeException { path: string; kind: string; maximumLines: number; validator: string; reason: string }
export interface SourceSizePolicy {
  defaultMaximumLines: number; sourceExtensions: readonly string[]; additionalSourceFiles?: readonly string[];
  declarationFiles?: readonly { path: string; maximumLines: number; kind: string; validator: string }[];
  declarationDirectories?: readonly { path: string; maximumLines: number; kind: string; validator: string }[];
  ignoredDirectories: readonly string[]; validators: readonly string[]; exceptions: readonly SourceSizeException[];
}

export const sourceSizePolicy: Readonly<SourceSizePolicy> = Object.freeze({
  defaultMaximumLines: 1000,
  sourceExtensions: Object.freeze([".css", ".js", ".mjs", ".rs", ".scss", ".ts", ".tsx"]),
  declarationDirectories: Object.freeze([
    { path: "quality/catalog/definitions", maximumLines: catalogStoragePolicy.shardLines.definitions, kind: "test-catalog", validator: "test-catalog-schema" },
    { path: "quality/catalog/coverage", maximumLines: catalogStoragePolicy.shardLines.coverage, kind: "test-catalog", validator: "test-catalog-schema" },
    { path: "quality/catalog/basis", maximumLines: catalogStoragePolicy.shardLines.basis, kind: "test-catalog", validator: "test-catalog-schema" },
    { path: "quality/catalog/sets", maximumLines: catalogStoragePolicy.shardLines.sets, kind: "test-catalog", validator: "test-catalog-schema" },
  ]),
  declarationFiles: Object.freeze([{ path: "quality/catalog/definitions.json", maximumLines: catalogStoragePolicy.manifestLines, kind: "test-catalog", validator: "test-catalog-schema" }]),
  ignoredDirectories: Object.freeze([
    ".git",
    ".test-results",
    ".runtime",
    ".sdable",
    "dist",
    "gen",
    "node_modules",
    "target",
  ]),
  validators: Object.freeze(["typescript-locale-shape", "test-catalog-schema"]),
  exceptions: Object.freeze([
    Object.freeze({
      path: "apps/desktop/src/i18n/locales/en-US.ts",
      kind: "locale-catalog",
      maximumLines: 2000,
      validator: "typescript-locale-shape",
      reason: "One cohesive locale catalog whose key and formatter shape is checked by src/i18n/locales.ts.",
    }),
    Object.freeze({
      path: "apps/desktop/src/i18n/locales/zh-CN.ts",
      kind: "locale-catalog",
      maximumLines: 2000,
      validator: "typescript-locale-shape",
      reason: "One cohesive locale catalog whose key and formatter shape is checked by src/i18n/locales.ts.",
    }),
  ]),
});
