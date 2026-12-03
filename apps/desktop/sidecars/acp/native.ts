import { spawn } from "node:child_process";
import { isCodexReviewNotification } from "./codex-facts.ts";
import { blockTurnInstructions } from "./turn-instructions.ts";
import { lines, send, type Wire } from "./wire.ts";
export async function post(path: string, value: Wire): Promise<Wire> {
  const response = await fetch(`${process.env.SDABLE_ACP_ENDPOINT}${path}`, {
    method: "POST", headers: { "content-type": "application/json", authorization: `Bearer ${process.env.SDABLE_ACP_TOKEN}` },
    body: JSON.stringify(value), signal: AbortSignal.timeout(25_000),
  });
  if (!response.ok) throw new Error(`ACP boundary failed (${response.status}): ${await response.text()}`);
  return response.json() as Promise<Wire>;
}
export async function hook(): Promise<void> {
  let input = "";
  for await (const bytes of process.stdin) input += bytes;
  const output = await post("/hook", JSON.parse(input));
  process.stdout.write(JSON.stringify(output));
}
export async function submitInstructionsHook(): Promise<void> {
  try {
    let input = "";
    for await (const bytes of process.stdin) input += bytes;
    const output = await post("/turn-instructions", JSON.parse(input));
    process.stdout.write(JSON.stringify(output));
  } catch {
    process.stdout.write(JSON.stringify(blockTurnInstructions()));
  }
}
export function native(): void {
  const executable = process.env.SDABLE_CODEX_PATH;
  if (!executable) throw new Error("Native Codex executable is missing");
  const child = spawn(executable, process.argv.slice(3), { stdio: ["pipe", "pipe", "pipe"] });
  child.stderr.pipe(process.stderr);
  const requests = new Map<string | number, Wire>();
  lines(process.stdin, message => {
    if (message.method && message.id !== undefined) requests.set(message.id, message);
    child.stdin.write(`${JSON.stringify(message)}\n`);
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
  process.stdin.on("end", () => child.stdin.end());
  process.on("SIGTERM", () => child.kill("SIGTERM"));
  child.on("error", error => { process.stderr.write(`${String(error)}\n`); process.exit(1); });
  child.on("exit", code => { void sequence.finally(() => process.exit(code ?? 1)); });
}
