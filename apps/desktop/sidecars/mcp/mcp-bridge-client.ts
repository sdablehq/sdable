import { ErrorCode, McpError } from "@modelcontextprotocol/sdk/types.js";
import { randomUUID } from "node:crypto";
import { createInterface } from "node:readline";
import type { Duplex } from "node:stream";

export function createMcpBridgeClient(socket: Duplex, token: string, timeoutMs = 30 * 60 * 1_000) {
  const pending = new Map<string, { resolve: (value: unknown) => void; reject: (error: Error) => void; cleanup: () => void }>();
  const lines = createInterface({ input: socket });
  let failure: Error | undefined;

  function takeRequest(id: string) {
    const request = pending.get(id);
    if (!request) return;
    pending.delete(id);
    request.cleanup();
    return request;
  }

  function failConnection(reason: string, cause?: unknown) {
    if (failure) return;
    failure = new Error(`${reason}; MCP execution outcome may be unknown`, { cause });
    for (const id of pending.keys()) takeRequest(id)?.reject(failure);
    lines.close();
    socket.destroy();
  }

  lines.on("error", (error: Error) => failConnection(`MCP bridge reader failed: ${error.message}`, error));
  socket.on("error", (error: Error) => failConnection(`MCP bridge connection failed: ${error.message}`, error));
  socket.on("close", () => failConnection("MCP bridge connection closed"));
  socket.on("end", () => failConnection("MCP bridge connection ended"));
  const eventHandlers = new Set<(event: string) => void>();
  lines.on("line", (line) => {
    let message: { id?: string; event?: string; result?: unknown; error?: { code?: unknown; message?: unknown } };
    try {
      message = JSON.parse(line);
      if (!message || typeof message !== "object") throw new Error("invalid message");
    } catch (error) {
      failConnection("MCP bridge returned an invalid message", error);
      return;
    }
    if (typeof message.event === "string") {
      for (const handler of [...eventHandlers]) handler(message.event);
      return;
    }
    if (typeof message.id === "string" && !("result" in message)
        && message.error?.code === ErrorCode.InvalidParams && typeof message.error.message === "string") {
      takeRequest(message.id)?.reject(new McpError(ErrorCode.InvalidParams, message.error.message));
      return;
    }
    if (typeof message.id !== "string" || !("result" in message) || "error" in message) {
      failConnection("MCP bridge returned an invalid response");
      return;
    }
    takeRequest(message.id)?.resolve(message.result);
  });

  function write(line: string) {
    try {
      socket.write(line, (error?: Error | null) => {
        if (error) failConnection(`MCP bridge write failed: ${error.message}`, error);
      });
    } catch (error) {
      failConnection(`MCP bridge write failed: ${String(error)}`, error);
    }
  }

  function cancelRequest(id: string, reason: string, dispatched: boolean, cause?: unknown) {
    const request = takeRequest(id);
    if (!request) return;
    request.reject(new Error(
      dispatched ? `${reason}; MCP execution outcome may be unknown` : `${reason} before dispatch`,
      { cause },
    ));
    if (dispatched) write(`${JSON.stringify({ token, cancel: id })}\n`);
  }

  function request(payload: Record<string, unknown>, signal?: AbortSignal): Promise<unknown> {
    if (failure) return Promise.reject(failure);
    if (signal?.aborted) return Promise.reject(new Error("MCP request cancelled before dispatch", { cause: signal.reason }));
    if (socket.destroyed || socket.writableEnded) {
      failConnection("MCP bridge is not writable");
      return Promise.reject(failure);
    }
    const id = randomUUID();
    return new Promise((resolve, reject) => {
      const line = `${JSON.stringify({ token, id, ...payload })}\n`;
      let dispatched = false;
      const abort = () => cancelRequest(id, `MCP request ${id} cancelled`, dispatched, signal?.reason);
      const timer = setTimeout(() => cancelRequest(id, `MCP request ${id} exceeded its deadline`, dispatched), timeoutMs);
      pending.set(id, { resolve, reject, cleanup: () => {
        clearTimeout(timer);
        signal?.removeEventListener("abort", abort);
      } });
      signal?.addEventListener("abort", abort, { once: true });
      if (signal?.aborted) abort();
      if (!pending.has(id)) return;
      dispatched = true;
      write(line);
    });
  }

  return {
    invoke: (name: string, arguments_: unknown, invocationId: string = randomUUID(), signal?: AbortSignal) =>
      request({ name, arguments: arguments_, invocationId }, signal),
    list: (signal?: AbortSignal) => request({ list: true }, signal),
    onEvent: (handler: (event: string) => void) => {
      eventHandlers.add(handler);
      return () => eventHandlers.delete(handler);
    },
  };
}
