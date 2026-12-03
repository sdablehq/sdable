import assert from "node:assert/strict";
import { test } from "vitest";
import { nativeTool } from "./cua-native.ts";
import { workerResponse } from "./worker-protocol.ts";

test("native check refusal preserves the same live call for corrected input", async () => {
  let effects = 0;
  const call = { raw: async () => { effects++; return { content: [], structuredContent: { observed: true } }; } };
  const request = (args: unknown) => nativeTool({ name: "get_window_state", arguments: args }, { pid: 42 }, call, ["get_window_state"]);
  const refused = await workerResponse(() => request({ pid: 99 }));
  assert.equal("rejection" in refused, true);
  assert.equal(effects, 0);
  const accepted = await workerResponse(() => request({ pid: 42 }));
  assert.deepEqual(accepted, { protocolVersion: 1, result: { content: [], structuredContent: { observed: true } } });
  assert.equal(effects, 1);
});

test("unknown native dependency failure remains an exception with original identity", async () => {
  const error = Object.assign(new Error("channel disconnected"), { errorId: "original" });
  await assert.rejects(workerResponse(() => nativeTool({ name: "get_window_state", arguments: {} }, { pid: 42 },
    { raw: async () => { throw error; } }, ["get_window_state"])), value => value === error);
});
