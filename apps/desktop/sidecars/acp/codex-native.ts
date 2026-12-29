import { spawn } from "node:child_process";
import { isCodexReviewNotification } from "./codex-facts.ts";
import { post } from "./native.ts";
import { lines, send, type Wire } from "./wire.ts";

export function native(): void {
  const executable = process.env.SDABLE_CODEX_PATH;
  if (!executable) throw new Error("Native Codex executable is missing");
  const structured = process.env.SDABLE_ACP_STRUCTURED === "1";
  delete process.env.SDABLE_ACP_STRUCTURED;
  const child = spawn(executable, process.argv.slice(3), { stdio: ["pipe", "pipe", "pipe"] });
  child.stderr.pipe(process.stderr);
  const requests = new Map<string | number, Wire>();
  const forward = (message: Wire) => {
    if (message.method && message.id !== undefined) requests.set(message.id, message);
    child.stdin.write(`${JSON.stringify(message)}\n`);
  };
  // Preserve input ordering while matching just the designated turn/start.
  let input = Promise.resolve();
  lines(process.stdin, message => {
    if (!structured) return forward(message);
    input = input.then(async () => {
      if (message.method === "turn/start") {
        const { schema } = await post("/structured-output", { threadId: message.params.threadId });
        if (schema) message.params.outputSchema = schema;
      }
      forward(message);
    }).catch(error => { process.stderr.write(`${String(error)}\n`); child.kill(); process.exitCode = 1; });
  });
  let sequence = Promise.resolve();
  lines(child.stdout, message => {
    sequence = sequence.then(async () => {
      const request = !message.method ? requests.get(message.id) : undefined;
      if (request) requests.delete(message.id);
      if (message.method?.startsWith("item/reasoning/") || isCodexReviewNotification(message.method) || ["turn/started", "turn/completed", "item/started", "item/completed"].includes(message.method) ||
          ["turn/start", "thread/read", "thread/resume", "thread/turns/list", "thread/items/list"].includes(request?.method)) {
        const observed = await post("/native", { message, request });
        for (const update of observed.reasoning ?? []) send({
          method: "item/reasoning/summaryTextDelta",
          params: { threadId: message.params.threadId, turnId: message.params.turnId,
            itemId: update.itemId, summaryIndex: 0, delta: update.delta },
        });
        if (message.method?.startsWith("item/reasoning/")) return;
      }
      send(message);
    }).catch(error => { process.stderr.write(`${String(error)}\n`); child.kill(); process.exitCode = 1; });
  });
  process.stdin.on("end", () => void input.then(() => child.stdin.end()));
  process.on("SIGTERM", () => child.kill("SIGTERM"));
  child.on("error", error => { process.stderr.write(`${String(error)}\n`); process.exit(1); });
  child.on("exit", code => { void sequence.finally(() => process.exit(code ?? 1)); });
}
