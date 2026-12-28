import { spawn, type ChildProcessWithoutNullStreams } from "node:child_process";
import { createInterface } from "node:readline";

export type Wire = Record<string, any>;
export type Send = (message: Wire) => void;
export const send: Send = message => process.stdout.write(`${JSON.stringify(message)}\n`);
export function lines(input: NodeJS.ReadableStream, receive: (message: Wire) => void): void {
  createInterface({ input }).on("line", line => {
    try { receive(JSON.parse(line)); }
    catch (error) { process.stderr.write(`ACP transport: ${String(error)}\n`); process.exitCode = 1; }
  });
}
export class Peer {
  readonly child: ChildProcessWithoutNullStreams;
  private sequence = 0;
  private pending = new Map<string, {
    resolve: (value: Wire) => void;
    reject: (error: Error) => void;
    observe: ((phase: "connectorPromptSent" | "connectorResponseRead", message: Wire) => void) | undefined;
  }>();
  constructor(program: string, args: string[], env: NodeJS.ProcessEnv, receive: Send) {
    this.child = spawn(program, args, { env, stdio: ["pipe", "pipe", "pipe"] });
    this.child.stderr.pipe(process.stderr);
    lines(this.child.stdout, message => {
      const pending = !message.method && this.pending.get(message.id);
      if (pending) {
        this.pending.delete(message.id);
        pending.observe?.("connectorResponseRead", message);
        message.error ? pending.reject(new Error(JSON.stringify(message.error))) : pending.resolve(message.result);
      } else receive(message);
    });
    const fail = (error: Error) => { for (const pending of this.pending.values()) pending.reject(error); this.pending.clear(); };
    this.child.on("error", fail);
    this.child.on("exit", (code, signal) => fail(new Error(`Upstream ACP exited (${code ?? signal})`)));
  }
  write(message: Wire): void { this.child.stdin.write(`${JSON.stringify(message)}\n`); }
  request(method: string, params: Wire, observe?: (phase: "connectorPromptSent" | "connectorResponseRead", message: Wire) => void): Promise<Wire> {
    const id = `sdable:${++this.sequence}`;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject, observe });
      const message = { jsonrpc: "2.0", id, method, params };
      this.write(message);
      observe?.("connectorPromptSent", message);
    });
  }
  close(): void { this.child.stdin.end(); this.child.kill("SIGTERM"); }
}
export function quoteShell(value: string): string {
  return process.platform === "win32" ? `"${value.replaceAll('"', '""')}"` : `'${value.replaceAll("'", "'\\''")}'`;
}

export function codexHookCommand(node: string, script: string, mode: "hook" | "submit-instructions"): string {
  if (process.platform === "win32") {
    // The connector passes TOML through a .cmd shim before PowerShell runs
    // the hook. Use dot invocation and keep cmd metacharacters out of paths.
    const literal = (value: string) => {
      const safe = value.replace(/['\u2018-\u201b&%!^()]/g, c => `'+[char]${c.charCodeAt(0)}+'`);
      return safe === value ? `'${value}'` : `('${safe}')`;
    };
    return `. ${literal(node)} ${literal(script)} ${mode}`;
  }
  return `${quoteShell(node)} ${quoteShell(script)} ${mode}`;
}
