import { STDIO_DEFAULT_MAX_BUFFER_SIZE, serializeMessage } from "@modelcontextprotocol/sdk/shared/stdio.js";
import type { Transport } from "@modelcontextprotocol/sdk/shared/transport.js";
import { CallToolRequestSchema, ErrorCode, JSONRPCMessageSchema, RequestIdSchema } from "@modelcontextprotocol/sdk/types.js";

export function createStdioTransport(): Transport {
  let parts: Buffer[] = [];
  let size = 0;
  const transport: Transport = {
    async start() {
      process.stdin.on("error", readError);
      process.stdin.on("data", read);
    },
    async close() {
      process.stdin.off("data", read);
      process.stdin.off("error", readError);
      process.stdin.pause();
      parts = [];
      size = 0;
      transport.onclose?.();
    },
    send(message) {
      return new Promise((resolve, reject) => {
        process.stdout.write(serializeMessage(message), error => error ? reject(error) : resolve());
      });
    },
  };
  function readError(error: Error) {
    transport.onerror?.(error);
    void transport.close();
  }
  function reply(code: ErrorCode, message: string, id?: string | number) {
    void transport.send({ jsonrpc: "2.0", id, error: { code, message } }).catch(readError);
  }
  function accept(line: string) {
    let raw: unknown;
    try {
      raw = JSON.parse(line);
    } catch {
      reply(ErrorCode.ParseError, "Invalid JSON");
      return;
    }
    const parsed = JSONRPCMessageSchema.safeParse(raw);
    if (!parsed.success) {
      const id = RequestIdSchema.safeParse(raw && typeof raw === "object" && "id" in raw ? raw.id : undefined);
      reply(ErrorCode.InvalidRequest, "Invalid JSON-RPC envelope", id.success ? id.data : undefined);
      return;
    }
    const frame = parsed.data;
    if ("method" in frame && frame.method === "tools/call" && "id" in frame) {
      const call = CallToolRequestSchema.safeParse(frame);
      if (!call.success) {
        reply(ErrorCode.InvalidParams, call.error.message, frame.id);
        return;
      }
    }
    transport.onmessage?.(frame);
  }
  function read(chunk: Buffer) {
    let start = 0;
    while (start < chunk.length) {
      const newline = chunk.indexOf(10, start);
      const part = chunk.subarray(start, newline < 0 ? chunk.length : newline);
      size += part.length;
      if (size > STDIO_DEFAULT_MAX_BUFFER_SIZE) {
        readError(new Error("MCP stdio frame exceeds the SDK size limit"));
        return;
      }
      parts.push(part);
      if (newline < 0) return;
      const line = parts.length === 1 ? part : Buffer.concat(parts, size);
      parts = [];
      size = 0;
      accept(line.toString("utf8"));
      start = newline + 1;
    }
  }
  return transport;
}
