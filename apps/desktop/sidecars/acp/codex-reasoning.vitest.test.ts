import { expect, test } from "vitest";
import { CodexFacts } from "./codex-facts.ts";
import { CLAIM, FACTS } from "./input.ts";
import { CodexReasoning } from "./codex-reasoning.ts";

test("completion rejects a rewritten sibling without consuming either channel suffix", () => {
  const reasoning = new CodexReasoning();
  reasoning.delta("i", "summary", 0, "Summary");
  reasoning.delta("i", "raw", 0, "Raw");
  expect(() => reasoning.complete({ id: "i", summary: ["Summary full"], content: ["bad"] })).toThrow("observed section prefix");
  expect(reasoning.complete({ id: "i", summary: ["Summary full"], content: ["Raw full"] }).map(frame => frame.content.text)).toEqual([" full", " full"]);
});

test("live deltas retain arrival order while cold replay retains actual native block order", () => {
  const live = new CodexFacts(() => {});
  const updates: any[] = [];
  const notify = (method: string, params: any) => {
    for (const carrier of live.observe({ message: { method, params: { threadId: "s", turnId: "t", ...params } } })) {
      updates.push(...live.project("s", { sessionUpdate: "agent_thought_chunk", messageId: carrier.itemId }));
    }
  };
  const bodies = (frames: any[]) => {
    const result: Record<string, string> = {};
    for (const frame of frames.filter(f => f.sessionUpdate === "agent_thought_chunk")) {
      const kind = frame._meta.sdable.reasoning.kind;
      result[kind] = (result[kind] ?? "") + frame.content.text;
    }
    return result;
  };
  for (const [method, indexKey] of [["summaryTextDelta", "summaryIndex"], ["textDelta", "contentIndex"]]) {
    notify(`item/reasoning/${method}`, { itemId: "i", [indexKey!]: 0, delta: "One" });
    notify(`item/reasoning/${method}`, { itemId: "i", [indexKey!]: 1, delta: "Two" });
    notify(`item/reasoning/${method}`, { itemId: "i", [indexKey!]: 0, delta: " extended" });
  }
  expect(bodies(updates)).toEqual({ summary: "One\n\nTwo\n\n extended", raw: "One\n\nTwo\n\n extended" });
  const item = { id: "i", type: "reasoning", summary: ["One extended full", "Two full"], content: ["One extended full", "Two full"] };
  notify("item/completed", { item });
  const completed = bodies(updates);
  expect(completed).toEqual({ summary: "One\n\nTwo\n\n extended full\n\n full", raw: "One\n\nTwo\n\n extended full\n\n full" });
  const count = updates.filter(f => f.sessionUpdate === "agent_thought_chunk").length;
  notify("item/completed", { item });
  expect(bodies(updates)).toEqual(completed);
  expect(updates.filter(f => f.sessionUpdate === "agent_thought_chunk")).toHaveLength(count);
  const cold = new CodexFacts(() => { throw new Error("replay cannot publish live output"); });
  cold.observe({ request: { method: "thread/items/list", params: { threadId: "s" } }, message: { result: { data: [{ turnId: "t", item }] } } });
  expect(bodies(cold.project("s", { sessionUpdate: "agent_thought_chunk", messageId: "i" }))).toEqual({ summary: item.summary.join("\n\n"), raw: item.content.join("\n\n") });
  expect(updates.every(f => f.messageId === "i" && f._meta[FACTS].itemId === "i")).toBe(true);
});

test("completion appends only unseen section suffixes without replacing the published prefix", () => {
  const facts = new CodexFacts(() => {});
  const frames: any[] = [];
  const notify = (method: string, params: any) => {
    for (const carrier of facts.observe({ message: { method, params: { threadId: "s", turnId: "t", ...params } } })) {
      frames.push(...facts.project("s", { sessionUpdate: "agent_thought_chunk", messageId: carrier.itemId }));
    }
  };
  notify("item/reasoning/summaryTextDelta", { itemId: "i", summaryIndex: 0, delta: "One" });
  notify("item/reasoning/summaryTextDelta", { itemId: "i", summaryIndex: 1, delta: "Two" });
  notify("item/completed", { item: { id: "i", type: "reasoning", summary: ["One full", "Two full"], content: [] } });
  let text = "";
  for (const frame of frames.filter(f => f.content)) text += frame.content.text;
  expect(text).toBe("One\n\nTwo\n\n full\n\n full");
});

test("native dual channels preserve sections, completion suffixes and exact identity without duplicate upstream thoughts", () => {
  const output: any[] = [];
  const facts = new CodexFacts(message => output.push(message.params.update));
  facts.begin({ sessionId: "s", prompt: [], _meta: { [FACTS]: { requestId: "request" } } });
  const notify = (method: string, params: any) => {
    const carriers = facts.observe({ message: { method, params: { threadId: "s", turnId: "t", ...params } } });
    for (const carrier of carriers) output.push(...facts.project("s", { sessionUpdate: "agent_thought_chunk", messageId: carrier.itemId }));
  };
  notify("turn/started", { turn: { id: "t" } });
  notify("item/started", { item: { id: "i", type: "reasoning" } });
  notify("item/reasoning/summaryPartAdded", { itemId: "i", summaryIndex: 0 });
  notify("item/reasoning/summaryTextDelta", { itemId: "i", summaryIndex: 0, delta: "First" });
  notify("item/reasoning/textDelta", { itemId: "i", contentIndex: 0, delta: "Raw" });
  notify("item/reasoning/summaryPartAdded", { itemId: "i", summaryIndex: 1 });
  notify("item/reasoning/summaryTextDelta", { itemId: "i", summaryIndex: 1, delta: "Second" });
  notify("item/completed", { item: { id: "i", type: "reasoning", summary: ["First", "Second full"], content: ["Raw full"] } });
  const thoughts = output.filter(u => u.sessionUpdate === "agent_thought_chunk");
  const text = (kind: string) => thoughts.filter(u => u._meta.sdable.reasoning.kind === kind).map(u => u.content.text).join("");
  expect(text("summary")).toBe("First\n\nSecond full");
  expect(text("raw")).toBe("Raw full");
  expect(thoughts.every(u => u.messageId === "i" && u._meta[FACTS].itemId === "i" && u._meta[FACTS].turn.id === "t")).toBe(true);
  expect(thoughts[0]._meta[CLAIM]).toBeUndefined();
  expect(output.at(-1).sessionUpdate).toBe("sdable_item_status");
  expect(facts.project("s", { sessionUpdate: "agent_thought_chunk", messageId: "i", content: { text: "duplicate" } })).toEqual([]);
  expect(facts.project("s", { sessionUpdate: "agent_thought_chunk", messageId: "gap", content: { text: "diagnostic" } })[0]?.content.text).toBe("diagnostic");
});

test("native history replaces the exact upstream item in place with both completed channels", () => {
  const facts = new CodexFacts(() => { throw new Error("history observation must not publish live output"); });
  const item = { id: "i", type: "reasoning", summary: ["One", "Two"], content: ["Private"] };
  facts.observe({ request: { method: "thread/items/list", params: { threadId: "s" } }, message: { result: { data: [{ turnId: "t", item }] } } });
  const official = { sessionUpdate: "agent_thought_chunk", messageId: "i", content: { type: "text", text: "One" } };
  const parts = facts.project("s", official);
  expect(parts.map(p => p.content.text)).toEqual(["One", "\n\nTwo", "Private"]);
  expect(parts.map(p => p._meta.sdable.reasoning.kind)).toEqual(["summary", "summary", "raw"]);
  expect(parts.every(p => p._meta[FACTS].itemId === "i" && p._meta["sdable.com/item-status"] === "completed")).toBe(true);
  expect(facts.project("s", official)).toEqual([]);
  expect(facts.project("other", official)).toHaveLength(1);
});

test("signature-only reasoning emits no visible historical row and complete-only preserves both bodies", () => {
  const output: any[] = [];
  const facts = new CodexFacts(message => output.push(message.params.update));
  for (const item of [{ id: "empty", type: "reasoning", summary: [], content: [] },
    { id: "full", type: "reasoning", summary: ["Summary"], content: ["Raw"] }]) {
    const carriers = facts.observe({ message: { method: "item/completed", params: { threadId: "s", turnId: "t", item } } });
    expect(output.filter(u => u.sessionUpdate === "agent_thought_chunk")).toHaveLength(0);
    for (const carrier of carriers) output.push(...facts.project("s", { sessionUpdate: "agent_thought_chunk", messageId: carrier.itemId }));
  }
  expect(output.filter(u => u.sessionUpdate === "agent_thought_chunk").map(u => u.content.text)).toEqual(["Summary", "Raw"]);
  expect(output.filter(u => u.sessionUpdate === "sdable_item_status")).toHaveLength(2);
});

test("empty and repeated section markers defer one paragraph until actual text arrives", () => {
  const facts = new CodexFacts(() => {});
  const frames: any[] = [];
  const notify = (method: string, params: any) => {
    for (const carrier of facts.observe({ message: { method, params: { threadId: "s", turnId: "t", itemId: "i", ...params } } })) {
      frames.push(...facts.project("s", { sessionUpdate: "agent_thought_chunk", messageId: carrier.itemId }));
    }
  };
  notify("item/reasoning/summaryPartAdded", { summaryIndex: 0 });
  notify("item/reasoning/summaryPartAdded", { summaryIndex: 1 });
  expect(frames).toEqual([]);
  notify("item/reasoning/summaryTextDelta", { summaryIndex: 1, delta: "First" });
  notify("item/reasoning/summaryPartAdded", { summaryIndex: 2 });
  notify("item/reasoning/summaryPartAdded", { summaryIndex: 2 });
  notify("item/reasoning/summaryTextDelta", { summaryIndex: 2, delta: "" });
  expect(frames.map(f => f.content.text)).toEqual(["First"]);
  notify("item/reasoning/summaryTextDelta", { summaryIndex: 2, delta: "Second" });
  notify("item/reasoning/summaryPartAdded", { summaryIndex: 2 });
  notify("item/reasoning/summaryTextDelta", { summaryIndex: 2, delta: " continued" });
  expect(frames.map(f => f.content.text)).toEqual(["First", "\n\nSecond", " continued"]);
});

test("large Chinese and emoji deltas remain byte-for-byte append-only through late sections and duplicate completion", () => {
  const reasoning = new CodexReasoning();
  const prefix = "中文🙂".repeat(6000);
  const frames = [
    ...reasoning.delta("large", "summary", 0, prefix),
    ...reasoning.delta("large", "summary", 1, "后节"),
    ...reasoning.delta("large", "summary", 0, "早节后续"),
  ];
  const item = { id: "large", summary: [prefix + "早节后续完成", "后节完成"], content: [] };
  frames.push(...reasoning.complete(item));
  expect(frames.map(f => f.content.text).join("")).toBe(prefix + "\n\n后节\n\n早节后续完成\n\n完成");
  expect(reasoning.complete(item)).toEqual([]);
});

test("completion cannot omit an observed section or consume its sibling's suffix before rejection", () => {
  const reasoning = new CodexReasoning();
  reasoning.delta("i", "summary", 1, "Second");
  reasoning.delta("i", "raw", 0, "Raw");
  expect(() => reasoning.complete({ id: "i", summary: ["First"], content: ["Raw full"] })).toThrow("observed section prefix");
  expect(reasoning.complete({ id: "i", summary: ["First", "Second full"], content: ["Raw full"] }).map(f => f.content.text))
    .toEqual(["\n\nFirst", "\n\n full", " full"]);
});
