import { test } from "vitest";
import assert from "node:assert/strict";
import { chatViewState, setViewChoice } from "./viewState";

test("display choices follow the history scope and remain bounded", () => {
  const scope = {};
  const state = chatViewState(scope);
  state.anchor = { messageId: "m1", offset: -17 };
  for (let i = 0; i < 513; i++) setViewChoice(state.tools, String(i), true);
  assert.equal(state.tools.size, 512);
  assert.equal(state.tools.has("0"), false);
  assert.equal(chatViewState(scope).anchor?.offset, -17);
  assert.equal(chatViewState({}).anchor, null);
  assert.equal(chatViewState({}).tools.size, 0);
});
