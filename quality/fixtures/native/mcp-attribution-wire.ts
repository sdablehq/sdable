import { readFileSync } from "node:fs";
import { mcpToolResult } from "../../../apps/desktop/sidecars/mcp/mcp-tool-result.ts";

const outcomes: unknown[] = JSON.parse(readFileSync(0, "utf8"));
const updates = outcomes.map((outcome, index) => {
    const result = mcpToolResult(outcome);
    const id = `mixed-part-${index}`;
    const name = index === 0 ? "sdable_read_context" : "sdable_request_url";
    return {
        sessionUpdate: "tool_call", toolCallId: id, name,
        title: "检查材料", status: "completed", rawOutput: { result, error: null },
    };
});
process.stdout.write(JSON.stringify(updates));
