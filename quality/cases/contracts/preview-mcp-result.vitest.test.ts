import assert from "node:assert/strict";
import { test } from "vitest";
import { mcpToolResult } from "../../../apps/desktop/sidecars/mcp/mcp-tool-result.ts";

test("standard result starts with equivalent business JSON and preserves legal upstream content", () => {
  const content = [
    { type: "text", text: "page", annotations: { audience: ["assistant"], priority: 0.7 } },
    { type: "image", data: "AQID", mimeType: "image/png", _meta: { image: "original" } },
    { type: "audio", data: "BAUG", mimeType: "audio/wav" },
    { type: "resource_link", uri: "file:///capture.png", name: "capture" },
    { type: "resource", resource: { uri: "file:///facts.txt", text: "facts" } },
  ];
  const data = { captureId: "capture", reason: "outside" };
  for (const isError of [false, true]) {
    const wire = mcpToolResult({ isError, message: "Actual operation result", data, content, _meta: { trace: 42 } });
    assert.equal(wire.isError, isError);
    assert.deepEqual(wire.structuredContent, { message: "Actual operation result", data });
    assert.deepEqual(JSON.parse(wire.content[0]!.type === "text" ? wire.content[0]!.text : "null"), wire.structuredContent);
    assert.deepEqual(wire.content.slice(1), content);
    assert.deepEqual(wire._meta, { trace: 42 });
    assert.ok(!JSON.stringify(wire.structuredContent).includes("AQID"));
  }
});

test("old execution envelopes cannot bypass the current mapping", () => {
  for (const old of [{ code: 0, data: {}, message: "ok" }, { _mcpNativeResult: { content: [] } }, { _mcpIsError: true }]) {
    assert.throws(() => mcpToolResult(old), /Invalid Sdable tool outcome/);
  }
});

test("only Host material attribution travels in result protocol metadata", () => {
  for (const isError of [false, true]) {
    const outcome = {
      isError, message: "Same business result", data: { saved: true },
      _meta: { trace: 42, "sdable.com/tool-invocation": { version: 1, invocationId: "host-material-call" } },
    };
    const first = mcpToolResult(outcome);
    assert.deepEqual(first._meta, {
      trace: 42, "sdable.com/tool-invocation": { version: 1, invocationId: "host-material-call" },
    });
    assert.equal(first.isError, isError);
    assert.ok(!JSON.stringify(first.content).includes("host-material-call"));
    assert.ok(!JSON.stringify(first.structuredContent).includes("host-material-call"));
    const ordinary = mcpToolResult({isError, message: "Context read", data: {items: []}});
    assert.equal(ordinary._meta, undefined);
  }
});
