import { CodexFacts } from "../../../apps/desktop/sidecars/acp/codex-facts.ts";

const live: unknown[] = [];
const facts = new CodexFacts(() => {});
const notify = (method: string, params: Record<string, unknown>) => {
  for (const carrier of facts.observe({ message: { method, params: { threadId: "session", turnId: "native", ...params } } })) {
    for (const update of facts.project("session", { sessionUpdate: "agent_thought_chunk", messageId: carrier.itemId })) {
      live.push({ method: "session/update", params: { sessionId: "session", update } });
    }
  }
};
for (const [method, field] of [["summaryTextDelta", "summaryIndex"], ["textDelta", "contentIndex"]] as const) {
  notify(`item/reasoning/${method}`, { itemId: "item", [field]: 0, delta: "One🌿" });
  notify(`item/reasoning/${method}`, { itemId: "item", [field]: 1, delta: "Two" });
}
const item = { id: "item", type: "reasoning", summary: ["One🌿 full end", "Two full"], content: ["One🌿 raw end", "Two raw"] };
const steeringAt = live.length;
notify("item/reasoning/summaryTextDelta", { itemId: "item", summaryIndex: 0, delta: " full" });
notify("item/reasoning/textDelta", { itemId: "item", contentIndex: 0, delta: " raw" });
notify("item/completed", { item });
notify("item/completed", { item });
const cold = new CodexFacts(() => { throw new Error("history observation cannot publish live output"); });
cold.observe({ request: { method: "thread/items/list", params: { threadId: "session" } }, message: { result: { data: [{ turnId: "native", item }] } } });
const replay = cold.project("session", { sessionUpdate: "agent_thought_chunk", messageId: "item" })
  .map(update => ({ method: "session/update", params: { sessionId: "session", update } }));
process.stdout.write(JSON.stringify({ live, replay, steeringAt, summary: "One🌿\n\nTwo\n\n full end\n\n full", raw: "One🌿\n\nTwo\n\n raw end\n\n raw",
  historySummary: item.summary.join("\n\n"), historyRaw: item.content.join("\n\n") }));
