import assert from "node:assert/strict";
import { afterEach, beforeEach, test, vi } from "vitest";
import type { PrincipleRecord } from "../../types/semantics";
import { defaultPrincipleSort, readPrincipleSort, sortPrinciples, writePrincipleSort } from "./principleSort";

function principle(key: string, scope: "global" | "project", application: "base" | "optional"): PrincipleRecord {
  return {
    key,
    title: key,
    content: `${key} content`,
    revision: 1,
    scope: scope === "global" ? { kind: "global" } : { kind: "project", projectId: "project" },
    application,
  };
}

const catalogue = [
  principle("project-optional", "project", "optional"),
  principle("global-optional", "global", "optional"),
  principle("project-base", "project", "base"),
  principle("global-base", "global", "base"),
];

function memoryStorage(): Storage {
  const values = new Map<string, string>();
  return {
    get length() { return values.size; },
    clear: () => { values.clear(); },
    getItem: (key: string) => values.get(key) ?? null,
    key: (index: number) => [...values.keys()][index] ?? null,
    removeItem: (key: string) => { values.delete(key); },
    setItem: (key: string, value: string) => { values.set(key, value); },
  };
}

beforeEach(() => { vi.stubGlobal("localStorage", memoryStorage()); });
afterEach(() => { vi.unstubAllGlobals(); });

test("scope and application each choose which value leads while preserving catalogue order", () => {
  const keys = (sort: typeof defaultPrincipleSort) => sortPrinciples(catalogue, sort).map(item => item.key);
  assert.deepEqual(keys({ scopeFirst: "global", applicationFirst: "base" }), [
    "global-base", "global-optional", "project-base", "project-optional",
  ]);
  assert.deepEqual(keys({ scopeFirst: "project", applicationFirst: "base" }), [
    "project-base", "project-optional", "global-base", "global-optional",
  ]);
  assert.deepEqual(keys({ scopeFirst: "global", applicationFirst: "optional" }), [
    "global-optional", "global-base", "project-optional", "project-base",
  ]);
  assert.deepEqual(keys({ scopeFirst: "project", applicationFirst: "optional" }), [
    "project-optional", "project-base", "global-optional", "global-base",
  ]);
});

test("same scope and application keep the original catalogue order", () => {
  const items = [
    principle("first", "project", "base"),
    principle("second", "project", "base"),
    principle("third", "project", "base"),
  ];
  assert.deepEqual(sortPrinciples(items, defaultPrincipleSort).map(item => item.key), ["first", "second", "third"]);
});

test("the view preference persists across projects and falls back to defaults", () => {
  assert.deepEqual(readPrincipleSort(), defaultPrincipleSort);
  writePrincipleSort({ scopeFirst: "project", applicationFirst: "optional" });
  assert.deepEqual(readPrincipleSort(), { scopeFirst: "project", applicationFirst: "optional" });
  localStorage.setItem("sdable.principles.sort", "{not json");
  assert.deepEqual(readPrincipleSort(), defaultPrincipleSort);
  vi.stubGlobal("localStorage", {
    getItem: () => { throw new Error("storage unavailable"); },
    setItem: () => { throw new Error("storage unavailable"); },
  });
  assert.deepEqual(readPrincipleSort(), defaultPrincipleSort);
  writePrincipleSort({ scopeFirst: "global", applicationFirst: "base" });
});
