import assert from "node:assert/strict";
import { afterEach, beforeEach, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { createProjectStore } from "../../state/project/projectStore";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { readSessionPage, type SessionPageCursor } from "./sessionNavigationPage";
beforeEach(() => vi.stubGlobal("window", { localStorage: { getItem: () => "zh-CN" } }));
afterEach(() => { clearMocks(); vi.unstubAllGlobals(); });

test("121 overall Sessions continue in bounded windows without publishing over Change or Board facts", async () => {
  const scope = createProjectStore("p");
  const facts = scope.store.getState().facts;
  const queries = scope.store.getState().queryPages;
  const calls: number[] = [];
  mockIPC((command, args) => {
    assert.equal(command, "get_project_session_page");
    const cursor = (args as { cursor: SessionPageCursor | null }).cursor;
    const start = cursor ? Number(cursor.sessionId) : 0;
    calls.push(start);
    return { sessions: Array.from({ length: Math.min(10, 121 - start) }, (_, i) => ({ session: agentSessionFixture({ id: String(start + i), projectId: "p", adapter: "codex", status: "disconnected" }), eventCount: 1, unreadCount: 0, activeTurn: false, sessionViews: [] })),
      nextCursor: start + 10 < 121 ? { sessionId: String(start + 10), startedAtMs: 0 } : null };
  });
  await readSessionPage(scope, null);
  assert.equal(scope.store.getState().sessions.navigationPage.value?.sessions.length, 10);
  while (scope.store.getState().sessions.navigationPage.value?.nextCursor) {
    await readSessionPage(scope, scope.store.getState().sessions.navigationPage.value!.nextCursor);
  }
  assert.equal(scope.store.getState().sessions.navigationPage.value?.sessions.length, 121);
  assert.deepEqual(calls, Array.from({ length: 13 }, (_, index) => index * 10));
  assert.equal(scope.store.getState().facts, facts);
  assert.equal(scope.store.getState().queryPages, queries);
  assert.equal(scope.canRelease(), true);
});
