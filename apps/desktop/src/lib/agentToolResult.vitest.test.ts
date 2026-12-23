import assert from "node:assert/strict";
import { test } from "vitest";
import { mcpToolResult } from "../../sidecars/mcp/mcp-tool-result.ts";
import { agentToolFailure, sdableToolResult } from "./agentToolResult.ts";

test("production MCP results preserve owner call status across structured, text and Provider transports", () => {
  const data = { requestId: "ready:1", status: "failed", code: 40001, error: { errorId: "historical" } };
  const mcp = mcpToolResult({ isError: false, message: "Receipt read", data,
    content: [{ type: "image", mimeType: "image/png", data: "AQID" }] });
  for (const wire of [mcp, { result: mcp, error: null }, { content: mcp.content, isError: false }]) {
    assert.deepEqual(sdableToolResult(JSON.stringify(wire)), data);
    assert.equal(agentToolFailure(JSON.stringify(wire)), null);
  }
  const { structuredContent, content } = mcp;
  assert.deepEqual(sdableToolResult(JSON.stringify({ result: { structuredContent, content }, error: null })), data);
  for (const outcome of [
    { isError: true, message: "Missing Scenario", data: { issues: ["missing Scenario"] } },
    { isError: true, message: "Storage failed", data: { errorId: "source" } },
  ]) {
    const wire = mcpToolResult(outcome);
    assert.equal(sdableToolResult(JSON.stringify(wire)), null);
    assert.deepEqual(agentToolFailure(JSON.stringify(wire)), wire);
  }
});

test("legacy material remains readable without inferring failures from arbitrary nested fields", () => {
  const receipt = { requestId: "old", result: { status: "continue" }, error: null };
  assert.deepEqual(sdableToolResult(JSON.stringify(receipt)), receipt);
  assert.equal(agentToolFailure(JSON.stringify({ data: { error: "document content" } })), null);
  assert.equal(agentToolFailure("interrupted output"), null);
});
