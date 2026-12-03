import assert from "node:assert/strict";
import { afterEach, beforeEach, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { createProjectStore } from "../../state/project/projectStore";
import type { SessionProjection } from "../../types/projection";
import { readSessionNavigation, retainSessionNavigation } from "./sessionNavigationRead";

beforeEach(() => vi.stubGlobal("window", { localStorage: { getItem: () => "zh-CN" } }));
afterEach(() => { clearMocks(); vi.unstubAllGlobals(); });
const row = (projectId = "p", id = "done"): SessionProjection => ({ session: agentSessionFixture({ id, projectId, adapter: "codex", status: "disconnected" }), sessionViews: ["definition-plan"], eventCount: 4, unreadCount: 0, activeTurn: false });

test("historical identity reads coalesce without adding terminal Sessions to the Rail", async () => {
  const scope = createProjectStore("p");
  const release = retainSessionNavigation(scope, "done");
  let count = 0;
  mockIPC((command, args) => {
    assert.equal(command, "get_session_navigation_projection");
    assert.deepEqual(args, { projectId: "p", sessionId: "done" });
    count++; return row();
  });
  const first = readSessionNavigation(scope, "done");
  assert.equal(first, readSessionNavigation(scope, "done"));
  await first;
  assert.equal(count, 1);
  assert.deepEqual(scope.store.getState().sessions.navigation.done?.value?.sessionViews, ["definition-plan"]);
  assert.deepEqual(scope.store.getState().facts.sessions, []);
  release();
  assert.deepEqual(scope.store.getState().sessions.navigation, {});
  assert.equal(scope.canRelease(), true);
});

test("identity failure remains visible through retry and clears only after successful read", async () => {
  const scope = createProjectStore("p"), release = retainSessionNavigation(scope, "cancelled");
  mockIPC(() => Promise.reject("navigation failed"));
  await readSessionNavigation(scope, "cancelled");
  const failed = scope.store.getState().sessions.navigation.cancelled!;
  assert.ok(failed.error);
  assert.equal(failed.value, null);
  let complete!: (value: SessionProjection) => void;
  mockIPC(() => new Promise<SessionProjection>(resolve => { complete = resolve; }));
  const retry = readSessionNavigation(scope, "cancelled");
  await vi.waitUntil(() => typeof complete === "function");
  assert.equal(scope.store.getState().sessions.navigation.cancelled?.error, failed.error);
  complete(row("p", "cancelled")); await retry;
  assert.equal(scope.store.getState().sessions.navigation.cancelled?.error, null);
  assert.equal(scope.store.getState().sessions.navigation.cancelled?.value?.session.id, "cancelled");
  assert.deepEqual(scope.store.getState().facts.sessions, []);
  release();
});

test("leaving a history target retains in-flight responsibility then releases its result", async () => {
  const scope = createProjectStore("p"), release = retainSessionNavigation(scope, "done");
  let complete!: (value: SessionProjection) => void;
  mockIPC(() => new Promise<SessionProjection>(resolve => { complete = resolve; }));
  const request = readSessionNavigation(scope, "done");
  await vi.waitUntil(() => typeof complete === "function"); release();
  assert.equal(scope.canRelease(), false);
  complete(row()); await request;
  assert.deepEqual(scope.store.getState().sessions.navigation, {});
  assert.equal(scope.canRelease(), true);
});
