import assert from "node:assert/strict";
import { test } from "vitest";
import { createProjectStore } from "./projectStore";
import { createHistorySnapshot, publishHistory } from "./sessionState";
import { bindHistoryIdentity, claimRetainedHistory, clearRetainedHistories, clearSessionHistories, currentHistoryIdentity, registerHistoryPresentationRetention, releaseHistoryIdentity, retainHistoryWindow, RETAINED_HISTORY_BYTES } from "./historyRetention";

test("retained windows have bounded LRU, page and byte budgets", () => {
  const scope = createProjectStore("p");
  const add = (id: string, pages = 1, size = 0) => {
    const key = JSON.stringify([id, "adapter", "provider", "workspace"]);
    publishHistory(scope, key, () => ({ ...createHistorySnapshot(), snapshotGeneration: 1, loadedPages: pages,
      events: size ? [{ eventId: id, sequence: 0, kind: "userMessage", content: "x".repeat(size), parts: [] }] : [] }));
    retainHistoryWindow(scope, key);
    return key;
  };
  const a = add("a"), b = add("b"), c = add("c");
  assert.equal(claimRetainedHistory(scope, a), true);
  retainHistoryWindow(scope, a);
  const d = add("d");
  assert.equal(scope.store.getState().sessions.histories[b], undefined);
  assert.deepEqual(scope.store.getState().sessions.retainedHistories, [c, a, d]);
  const oversized = add("huge", 1, 8 * 1024 * 1024);
  const tooManyPages = add("pages", 5);
  assert.equal(scope.store.getState().sessions.histories[oversized], undefined);
  assert.equal(scope.store.getState().sessions.histories[tooManyPages], undefined);
  clearSessionHistories(scope, "a");
  assert.equal(scope.store.getState().sessions.histories[a], undefined);
  clearRetainedHistories(scope);
  assert.deepEqual(scope.store.getState().sessions.retainedHistories, []);
  assert.deepEqual(scope.store.getState().sessions.histories, {});
});

test("identity changes and close fence late reader releases", () => {
  const scope = createProjectStore("p");
  const oldKey = JSON.stringify(["s", "adapter", "old", "workspace"]);
  const newKey = JSON.stringify(["s", "adapter", "new", "workspace"]);
  const oldToken = bindHistoryIdentity(scope, "s", oldKey);
  publishHistory(scope, oldKey, () => ({ ...createHistorySnapshot(), snapshotGeneration: 1, loadedPages: 1 }));
  const newToken = bindHistoryIdentity(scope, "s", newKey);
  retainHistoryWindow(scope, oldKey, oldToken);
  assert.equal(scope.store.getState().sessions.histories[oldKey], undefined);
  publishHistory(scope, newKey, () => ({ ...createHistorySnapshot(), snapshotGeneration: 1, loadedPages: 4 }));
  clearRetainedHistories(scope);
  retainHistoryWindow(scope, newKey, newToken);
  assert.equal(scope.store.getState().sessions.histories[newKey], undefined);
});

test("retained history includes the readable presentation in its existing byte budget", () => {
  const scope = createProjectStore("p");
  const key = JSON.stringify(["s", "adapter", "provider", "workspace"]);
  const snapshot = { ...createHistorySnapshot(), snapshotGeneration: 1, loadedPages: 1 };
  const historyBytes = new TextEncoder().encode(JSON.stringify(snapshot)).byteLength;
  let presentationBytes: number | null = RETAINED_HISTORY_BYTES - historyBytes;
  registerHistoryPresentationRetention(snapshot.presentationScope, () => presentationBytes);
  publishHistory(scope, key, () => snapshot);
  retainHistoryWindow(scope, key);
  assert.equal(claimRetainedHistory(scope, key), true);
  assert.equal(scope.store.getState().sessions.histories[key]?.presentationScope, snapshot.presentationScope);

  presentationBytes++;
  retainHistoryWindow(scope, key);
  assert.equal(scope.store.getState().sessions.histories[key], undefined);
  assert.deepEqual(scope.store.getState().sessions.retainedHistories, []);

  publishHistory(scope, key, () => snapshot);
  presentationBytes = null;
  retainHistoryWindow(scope, key);
  assert.equal(scope.store.getState().sessions.histories[key], undefined);

  const recovered = { ...createHistorySnapshot(), snapshotGeneration: 2, loadedPages: 1 };
  publishHistory(scope, key, () => recovered);
  retainHistoryWindow(scope, key);
  assert.equal(claimRetainedHistory(scope, key), true);
  assert.equal(scope.store.getState().sessions.histories[key]?.presentationScope, recovered.presentationScope);
});

test("released readers do not accumulate Session identity tokens", () => {
  const scope = createProjectStore("p");
  const tokens: Array<{ id: string; token: object }> = [];
  for (let i = 0; i < 100; i++) {
    const id = `s${i}`, key = JSON.stringify([id, "adapter", "provider", "workspace"]);
    const token = bindHistoryIdentity(scope, id, key);
    publishHistory(scope, key, () => ({ ...createHistorySnapshot(), snapshotGeneration: 1, loadedPages: 1 }));
    retainHistoryWindow(scope, key, token);
    releaseHistoryIdentity(scope, id, token);
    tokens.push({ id, token });
  }
  assert.ok(tokens.every(({ id, token }) => !currentHistoryIdentity(scope, id, token)));
  assert.equal(scope.store.getState().sessions.retainedHistories.length, 3);
});

test("synchronous reentry during retention receives a token that old cleanup cannot retire", () => {
  const scope = createProjectStore("p"), id = "s";
  const key = JSON.stringify([id, "adapter", "provider", "workspace"]);
  const oldToken = bindHistoryIdentity(scope, id, key);
  publishHistory(scope, key, () => ({ ...createHistorySnapshot(), snapshotGeneration: 1, loadedPages: 1 }));
  let newToken: object | undefined;
  const stop = scope.store.subscribe(state => {
    if (state.sessions.retainedHistories.includes(key) && !newToken) newToken = bindHistoryIdentity(scope, id, key);
  });
  retainHistoryWindow(scope, key, oldToken);
  stop();
  assert.ok(newToken);
  assert.notEqual(newToken, oldToken);
  releaseHistoryIdentity(scope, id, oldToken);
  assert.equal(currentHistoryIdentity(scope, id, newToken), true);
});
