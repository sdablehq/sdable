import { mcpToolResult } from "./mcp-tool-result.ts";
import { createMcpBridgeClient } from "./mcp-bridge-client.ts";
import { connect } from "node:net";
import { createHash, randomUUID } from "node:crypto";
import { Server } from "@modelcontextprotocol/sdk/server/index.js";
import { createStdioTransport } from "./mcp-stdio-transport.ts";
import {
  CallToolRequestSchema,
  ListToolsRequestSchema,
  type Tool,
  type ToolAnnotations,
} from "@modelcontextprotocol/sdk/types.js";

type ToolDefinition = { name: string; description: string; inputSchema: Tool["inputSchema"]; outputSchema: Tool["outputSchema"]; annotations?: ToolAnnotations };
const [endpoint = "", token = ""] = process.argv.slice(2);
const [host, portText] = endpoint.split(":");
const socket = connect({ host, port: Number(portText) });
const bridge = createMcpBridgeClient(socket, token);
socket.write(`${JSON.stringify({ token, authenticate: true })}\n`);

async function advertisedTools(signal: AbortSignal): Promise<Tool[]> {
  const definitions = (await bridge.list(signal)) as ToolDefinition[];
  if (!Array.isArray(definitions)) throw new Error("Sdable MCP bridge returned no tool catalog");
  return definitions.map((definition) => ({
    name: definition.name,
    description: definition.description,
    inputSchema: definition.inputSchema,
    outputSchema: definition.outputSchema,
    annotations: definition.annotations,
  }));
}

const server = new Server(
  { name: "sdable", version: "1.0.0" },
  { capabilities: { tools: { listChanged: true } } },
);
server.setRequestHandler(ListToolsRequestSchema, async (_request, extra) => ({ tools: await advertisedTools(extra.signal) }));
const invocationNamespace = randomUUID();
server.setRequestHandler(CallToolRequestSchema, async (request, extra) => {
  const invocationId = createHash("sha256")
    .update(JSON.stringify([invocationNamespace, extra.requestId]))
    .digest("hex");
  return mcpToolResult(await bridge.invoke(
    request.params.name, request.params.arguments ?? {}, invocationId, extra.signal,
  ));
});
bridge.onEvent(async (event) => {
  if (event !== "toolsChanged") return;
  await server.sendToolListChanged();
});

await server.connect(createStdioTransport());
