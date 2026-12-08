import assert from "node:assert/strict";
import { test } from "vitest";
import { readFileSync } from "node:fs";
import { parseNameStatus } from "../../../tooling/build/src/release/git.ts";
import { deriveReleaseSets, type ReleaseFramework, type ReleaseProduct, type WorkspacePackage } from "../../../tooling/build/src/release/framework.ts";

const root = "/fixture";
function pkg(name: string, path: string, dependencies: string[] = []): WorkspacePackage {
  return { name, root: path, manifest: { name }, workspaceDependencies: dependencies };
}
function product(id: string, path: string): ReleaseProduct {
  return { id, root: path, version: "0.1.0", manifest: { name: `@sdable/${id}` }, nativeTargets: [], resources: [] };
}
function fixture(): ReleaseFramework {
  return {
    root,
    config: { "separate-pull-requests": true, packages: {} },
    packages: new Map([
      ["desktop", pkg("desktop", "apps/desktop", ["contracts", "brand", "build"])],
      ["web", pkg("web", "previews/web", ["service", "build"])],
      ["tauri", pkg("tauri", "previews/tauri", ["service", "contracts", "brand", "build"])],
      ["service", pkg("service", "packages/service-runtime", ["contracts"])],
      ["contracts", pkg("contracts", "packages/preview-contracts")],
      ["brand", pkg("brand", "assets/brand")],
      ["build", pkg("build", "tooling/build")],
    ]),
    products: new Map([
      ["app", product("app", "apps/desktop")],
      ["preview-web", product("preview-web", "previews/web")],
      ["preview-tauri", product("preview-tauri", "previews/tauri")],
    ]),
    native: new Map([
      ["crates/sdable-core", new Set(["app", "preview-web", "preview-tauri"])],
      ["previews/web/native", new Set(["preview-web"])],
    ]),
  };
}

test("workspace reverse consumers form the validation set", () => {
  const framework = fixture();
  const impact = deriveReleaseSets([{ status: "M", after: "packages/preview-contracts/src/browser.ts" }], framework);
  assert.deepEqual(impact.validationSet, ["app", "preview-tauri", "preview-web"]);
  assert.deepEqual(impact.unknown, []);
});

test("brand and native targets reach only their declared consumers", () => {
  const framework = fixture();
  assert.deepEqual(deriveReleaseSets([{ status: "M", after: "assets/brand/icon.svg" }], framework).validationSet, ["app", "preview-tauri"]);
  assert.deepEqual(deriveReleaseSets([{ status: "M", after: "previews/web/native/Sources/main.swift" }], framework).validationSet, ["preview-web"]);
  assert.deepEqual(deriveReleaseSets([{ status: "M", after: "crates/sdable-core/src/lib.rs" }], framework).validationSet, ["app", "preview-tauri", "preview-web"]);
});

test("declared shipped legal resources retain real consumers", () => {
  const framework = fixture();
  for (const item of framework.products.values()) {
    const manifest = JSON.parse(readFileSync(new URL(`../../../${item.root}/package.json`, import.meta.url), "utf8"));
    item.resources = manifest.sdableDelivery.resources ?? [];
  }
  for (const [path, expected] of [
    ["LICENSE", ["app", "preview-tauri", "preview-web"]],
    ["TRADEMARK.md", ["app", "preview-tauri", "preview-web"]],
    ["THIRD_PARTY_NOTICES.md", ["app", "preview-tauri", "preview-web"]],
  ] as const) {
    const impact = deriveReleaseSets([{ status: "M", after: path }], framework);
    assert.deepEqual(impact.validationSet, expected);
    assert.deepEqual(impact.unknown, []);
  }
});

test("delete and rename inspect baseline source and current destination", () => {
  const current = fixture();
  const baseline = fixture();
  const impact = deriveReleaseSets([
    { status: "D", before: "previews/web/src/removed.ts" },
    { status: "R100", before: "apps/desktop/src/moved.ts", after: "previews/tauri/src/moved.ts" },
  ], current, baseline);
  assert.deepEqual(impact.validationSet, ["app", "preview-tauri", "preview-web"]);
  assert.deepEqual(impact.unknown, []);
  assert.ok(impact.causes.app?.includes("R100:apps/desktop/src/moved.ts"));
  assert.ok(impact.causes["preview-tauri"]?.includes("R100:previews/tauri/src/moved.ts"));
});

test("Git name-status parser retains delete and both rename endpoints", () => {
  assert.deepEqual(parseNameStatus(Buffer.from("D\0previews/web/src/gone.ts\0R100\0apps/desktop/src/old.ts\0previews/tauri/src/new.ts\0")), [
    { status: "D", before: "previews/web/src/gone.ts" },
    { status: "R100", before: "apps/desktop/src/old.ts", after: "previews/tauri/src/new.ts" },
  ]);
});

test("workspace declaration validates current consumers", () => {
  const impact = deriveReleaseSets([{ status: "M", after: "pnpm-workspace.yaml" }], fixture());
  assert.deepEqual(impact.validationSet, ["app", "preview-tauri", "preview-web"]);
  assert.deepEqual(impact.unknown, []);
});

test("unowned production input fails closed", () => {
  const impact = deriveReleaseSets([{ status: "A", after: "modules/unknown/entry.ts" }], fixture());
  assert.deepEqual(impact.unknown, ["modules/unknown/entry.ts"]);
});

test("release intent markers no longer select products", () => {
  const impact = deriveReleaseSets([{ status: "A", after: "previews/tauri/changes/selected.json" }], fixture());
  assert.deepEqual(impact.validationSet, ["preview-tauri"]);
  assert.deepEqual(impact.unknown, []);
  assert.deepEqual(Object.keys(impact).sort(), ["causes", "unknown", "validationSet"]);
});
