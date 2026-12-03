import { test } from "vitest";
import assert from "node:assert/strict";
import { executionGraph } from "../../../apps/desktop/src/features/actions/executionGraph.ts";

test("recorded fork and join draw only declared edges and propagate failed dependencies", () => {
  const graph = executionGraph([{key:"root",status:"completed"},{key:"a",status:"failed",dependsOn:["root"]},{key:"b",status:"completed",dependsOn:["root"]},{key:"join",status:"pending",dependsOn:["a","b"]}]);
  assert.equal(graph.levels.get("a"),graph.levels.get("b"));
  assert.equal(graph.levels.get("join"),2);
  assert.deepEqual(graph.edges, [{from:"root",to:"a"},{from:"root",to:"b"},{from:"a",to:"join"},{from:"b",to:"join"}]);
  assert.deepEqual([...graph.blocked],["a","join"]);
});

test("duplicate, missing and cyclic dependencies cannot draw invented edges", () => {
  for (const steps of [
    [{key:"a",status:"pending" as const},{key:"a",status:"failed" as const}],
    [{key:"a",status:"pending" as const,dependsOn:["missing"]}],
    [{key:"a",status:"pending" as const,dependsOn:["b"]},{key:"b",status:"pending" as const,dependsOn:["a"]}],
  ]) {
    const graph = executionGraph(steps);
    assert.ok(graph.errors.length);
    assert.deepEqual(graph.edges, []);
  }
});
