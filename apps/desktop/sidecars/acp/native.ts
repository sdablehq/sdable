import { blockTurnInstructions } from "./turn-instructions.ts";
import type { Wire } from "./wire.ts";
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
