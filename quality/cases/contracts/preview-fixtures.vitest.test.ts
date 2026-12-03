import assert from "node:assert/strict";
import vm from "node:vm";
import { test } from "vitest";
import {
  buildFixtureSetFromResponses,
  buildIpcStubSource,
  digestFixtureSet,
  matchHttpFixture,
  matchUrlPattern,
  validateFixtureSet,
  type FixtureSet,
  type IpcFixture,
} from "../../../previews/web/src/preview-fixtures.ts";
import { required } from "../../fixtures/assertions.ts";

interface TauriInternals {
  invoke(command: string, args?: Record<string, unknown>): Promise<unknown>;
  metadata: { currentWindow: { label: string } };
}

function httpSet(): FixtureSet {
  return {
    schemaVersion: 1,
    boundary: "httpFetch",
    http: [{ url: "**/api/projects", method: "GET", status: 200, headers: { "content-type": "application/json" }, body: "[]" }],
    ipc: [],
  };
}

test("validateFixtureSet accepts a valid httpFetch set", () => {
  assert.deepEqual(validateFixtureSet(httpSet()), { ok: true });
});

test("validateFixtureSet rejects cross-boundary and malformed sets", () => {
  assert.ok(!validateFixtureSet({ ...httpSet(), ipc: [{ command: "x", value: 1 }] }).ok);
  assert.ok(!validateFixtureSet({ ...httpSet(), http: [] }).ok);
  assert.ok(!validateFixtureSet({ ...httpSet(), http: [{ url: "/api", status: 99, body: "" }] }).ok);
  assert.ok(!validateFixtureSet({ ...httpSet(), schemaVersion: 9 }).ok);
  assert.ok(!validateFixtureSet({ ...httpSet(), boundary: "webSocket" }).ok);
});

test("tauriIpc sets require unique command handlers", () => {
  const ipc: IpcFixture[] = [
    { command: "list_projects", args: null, value: [] },
    { command: "list_projects", args: null, value: [{}] },
  ];
  assert.ok(!validateFixtureSet({ schemaVersion: 1, boundary: "tauriIpc", http: [], ipc }).ok);
  assert.deepEqual(
    validateFixtureSet({ schemaVersion: 1, boundary: "tauriIpc", http: [], ipc: [ipc[0]] }),
    { ok: true },
  );
});

test("url matching supports exact and trailing wildcard patterns", () => {
  assert.equal(matchUrlPattern("**/api/projects", "http://localhost:4000/api/projects"), true);
  assert.equal(matchUrlPattern("**/api/projects", "http://localhost:4000/api/projects/1"), false);
  assert.equal(matchUrlPattern("http://x/api", "http://x/api"), true);
  assert.equal(matchUrlPattern("http://x/api", "http://x/other"), false);
});

test("http fixture matching respects method and order", () => {
  const set = {
    ...httpSet(),
    http: [
      { url: "**/api/items", method: "POST", status: 201, headers: {}, body: "{}" },
      { url: "**/api/items", method: "GET", status: 200, headers: {}, body: "[]" },
    ],
  };
  assert.equal(matchHttpFixture(set, "http://h/api/items", "get")?.status, 200);
  assert.equal(matchHttpFixture(set, "http://h/api/items", "POST")?.status, 201);
  assert.equal(matchHttpFixture(set, "http://h/api/other", "GET"), null);
});

test("fixture digests are stable and input-sensitive", () => {
  const set = httpSet();
  assert.equal(digestFixtureSet(set), digestFixtureSet(set));
  const changed = { ...set, http: [{ ...required(set.http[0]), body: "[{}]" }] };
  assert.notEqual(digestFixtureSet(set), digestFixtureSet(changed));
});

test("IPC stub serves known commands and returns undefined for unknown ones", async () => {
  const source = buildIpcStubSource([
    { command: "list_projects", args: null, value: [] },
    { command: "get_project", args: { projectId: "a" }, value: { id: "a" } },
  ]);
  const sandbox: { window: { __TAURI_INTERNALS__?: TauriInternals } } = { window: {} };
  vm.createContext(sandbox);
  vm.runInContext(source, sandbox);
  const internals = required(sandbox.window.__TAURI_INTERNALS__, "IPC stub must install Tauri internals");
  assert.equal(typeof internals.invoke, "function");
  assert.equal(internals.metadata.currentWindow.label, "main");
  assert.equal(JSON.stringify(await internals.invoke("list_projects", {})), "[]");
  assert.equal(JSON.stringify(await internals.invoke("get_project", { projectId: "a" })), "{\"id\":\"a\"}");
  assert.equal(await internals.invoke("get_project", { projectId: "b" }), undefined);
  assert.equal(await internals.invoke("unknown_command"), undefined);
});

test("recorded responses normalize, dedupe and sanitize headers", () => {
  const set = buildFixtureSetFromResponses([
    { url: "http://h/api/a", method: "get", status: 200, headers: { "content-type": "application/json; charset=utf-8" }, body: "[]" },
    { url: "http://h/api/a", method: "GET", status: 200, headers: {}, body: "[]" },
    { url: "http://h/api/b", method: "POST", status: 201, headers: { "content-type": "application/json" }, body: "{}" },
    { url: "http://h/api/err", method: "GET", status: 502, headers: {}, body: "{}" },
  ]);
  assert.equal(set.boundary, "httpFetch");
  assert.equal(set.http.length, 3);
  assert.equal(required(set.http[0]).method, "GET");
  assert.deepEqual(required(set.http[0]).headers, { "content-type": "application/json" });
  assert.equal(required(set.http[1]).method, "POST");
  assert.equal(required(set.http[2]).status, 502);
});
