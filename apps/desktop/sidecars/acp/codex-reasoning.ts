import type { Wire } from "./wire.ts";
type Channel = "summary" | "raw";
type State = { parts: Map<number, string>; lastIndex?: number; boundary: boolean };
export class CodexReasoning {
  private channels = new Map<Channel, State>();
  private state(channel: Channel): State {
    let state = this.channels.get(channel);
    if (!state) { state = { parts: new Map(), boundary: false }; this.channels.set(channel, state); }
    return state;
  }
  section(channel: Channel, index: number): void {
    const state = this.state(channel);
    if (state.lastIndex !== undefined && state.lastIndex !== index) state.boundary = true;
  }
  delta(id: string, channel: Channel, index: number, text: string): Wire[] {
    if (!text) return [];
    const state = this.state(channel);
    const separator = state.lastIndex !== undefined && (state.boundary || state.lastIndex !== index) ? "\n\n" : "";
    state.parts.set(index, (state.parts.get(index) ?? "") + text);
    state.lastIndex = index;
    state.boundary = false;
    return [{ sessionUpdate: "agent_thought_chunk", messageId: id,
      content: { type: "text", text: separator + text },
      _meta: { sdable: { reasoning: { version: 1, kind: channel } } } }];
  }
  complete(item: Wire): Wire[] {
    const updates: Wire[] = [];
    for (const [channel, parts] of [["summary", item.summary], ["raw", item.content]] as const) {
      for (const [index, observed] of this.channels.get(channel)?.parts ?? []) {
        if (!parts || !(parts[index] ?? "").startsWith(observed)) {
          throw new Error("Native reasoning completion changed an observed section prefix");
        }
      }
    }
    for (const [channel, parts] of [["summary", item.summary], ["raw", item.content]] as const) {
      for (const [index, text] of (parts ?? []).entries()) {
        const observed = this.channels.get(channel)?.parts.get(index) ?? "";
        updates.push(...this.delta(item.id, channel, index, text.slice(observed.length)));
      }
    }
    return updates;
  }
}
