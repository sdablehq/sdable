import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";
import { INPUT_MATCH, ITEM, updateId, type ReplayInputMatch } from "./input.ts";
import type { Wire } from "./wire.ts";

export type ClaudeInputMatch = Omit<ReplayInputMatch, "version">;
export type ClaudeHistory = { locations: Map<string, number>; inputs: Map<string, ClaudeInputMatch> };

function owningUserMessage(
  entry: Wire,
  byId: Map<string, Wire>,
  session: string,
): string | undefined {
  const visited = new Set<string>();
  let parent = entry.parentUuid;
  while (typeof parent === "string") {
    if (visited.has(parent)) return undefined;
    visited.add(parent);
    const ancestor = byId.get(parent);
    if (!ancestor) return undefined;
    if (ancestor.isSidechain || ancestor.parent_tool_use_id || ancestor.parent_agent_id) return undefined;
    if (typeof ancestor.sessionId === "string" && ancestor.sessionId !== session) return undefined;
    if (ancestor.type === "user") return ancestor.uuid;
    if (ancestor.type !== "attachment") return undefined;
    parent = ancestor.parentUuid;
  }
  return undefined;
}

function attachmentInput(entry: Wire): ClaudeInputMatch | undefined {
  const attachment = entry.attachment;
  if (!attachment || attachment.type !== "hook_additional_context" || attachment.hookEvent !== "UserPromptSubmit") return;
  const content = Array.isArray(attachment.content) ? attachment.content
    : typeof attachment.content === "string" ? [attachment.content] : [];
  for (const text of [...content].reverse()) {
    if (typeof text !== "string") continue;
    const segments = text.split("\n\n");
    for (let index = segments.length - 1; index >= 0; index--) {
      const segment = segments[index];
      if (segment === undefined) continue;
      let value: Wire;
      try { value = JSON.parse(segment); } catch { continue; }
      const toolContext = value?.toolContext;
      const current = toolContext?.sources?.currentInput;
      const target = toolContext?.target;
      if (!current || !target) continue;
      const { sessionId, turnId, eventId } = current;
      if (typeof sessionId !== "string" || typeof turnId !== "string" || typeof eventId !== "string") continue;
      if (sessionId !== target.sessionId || turnId !== target.turnId) continue;
      return { sessionId, turnId, eventId };
    }
  }
  return undefined;
}

export function projectClaudeHistory(entries: Wire[], leaf: string, session: string): ClaudeHistory {
  const byId = new Map(entries.filter(e => e.uuid).map(e => [e.uuid, e]));
  const chain: Wire[] = [], visited = new Set<string>();
  let id: string | undefined = leaf;
  while (id) {
    if (visited.has(id)) throw new Error("Claude transcript parent chain contains a cycle");
    visited.add(id);
    const entry = byId.get(id);
    if (!entry) throw new Error(`Claude transcript omitted parent ${id}`);
    chain.push(entry);
    id = entry.type === "system" && entry.subtype === "compact_boundary" ? entry.logicalParentUuid ?? entry.parentUuid : entry.parentUuid;
  }
  chain.reverse();
  const locations = new Map<string, number>();
  const inputs = new Map<string, ClaudeInputMatch>();
  const ambiguous = new Set<string>();
  for (const [rank, entry] of chain.entries()) {
    if (entry.isSidechain || entry.parent_tool_use_id || entry.parent_agent_id) continue;
    locations.set(entry.uuid, rank);
    if (entry.type === "assistant" && entry.message?.id) locations.set(entry.message.id, rank);
    for (const block of Array.isArray(entry.message?.content) ? entry.message.content : []) {
      if (block.type === "tool_use") locations.set(block.id, rank);
    }
    if (entry.type !== "attachment" || typeof entry.sessionId === "string" && entry.sessionId !== session) continue;
    const match = attachmentInput(entry);
    const owner = match ? owningUserMessage(entry, byId, session) : undefined;
    if (!match || !owner) continue;
    const existing = inputs.get(owner);
    if (existing && (existing.sessionId !== match.sessionId || existing.turnId !== match.turnId || existing.eventId !== match.eventId)) {
      ambiguous.add(owner);
    } else inputs.set(owner, match);
  }
  for (const owner of ambiguous) inputs.delete(owner);
  return { locations, inputs };
}

async function claudeReaders(entry: string) {
  const require = createRequire(entry);
  const sdk = await import(pathToFileURL(require.resolve("@anthropic-ai/claude-agent-sdk")).href);
  const reader = await import(pathToFileURL(join(dirname(entry), "resumed-session.js")).href);
  return { sdk, reader };
}
export async function supportsClaudeBoundaries(entry: string): Promise<boolean> {
  const { sdk, reader } = await claudeReaders(entry);
  return ["Stop", "PostToolBatch"].every(event => sdk.HOOK_EVENTS?.includes(event)) &&
    typeof sdk.getSessionMessages === "function" && typeof reader.loadFullSessionHistory === "function";
}
export async function readClaudeHistory(entry: string, session: string): Promise<ClaudeHistory> {
  const { sdk, reader } = await claudeReaders(entry);
  const messages: Wire[] = await sdk.getSessionMessages(session);
  if (!messages.length) return { locations: new Map(), inputs: new Map() };
  const records: Wire[] = await reader.loadFullSessionHistory(session);
  return projectClaudeHistory(records, messages.at(-1)!.uuid, session);
}
export function mergeClaudeReplay(updates: Wire[], history: ClaudeHistory): Wire[] {
  return updates.map(update => {
    const rank = history.locations.get(updateId(update) ?? "");
    const input = update.sessionUpdate === "user_message_chunk" && typeof update.messageId === "string"
      ? history.inputs.get(update.messageId) : undefined;
    return { ...update, _meta: { ...update._meta,
      ...(input ? { [INPUT_MATCH]: { version: 1, ...input } } : {}),
      ...(["agent_message_chunk", "agent_thought_chunk"].includes(update.sessionUpdate) && rank !== undefined ? { [ITEM]: "completed" } : {}),
    } };
  });
}
