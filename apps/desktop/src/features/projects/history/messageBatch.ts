import type { AgentMessageUpdate } from "../../../types/session";

export function createHistoryMessageBatch() {
  let updates: AgentMessageUpdate[] = [];
  let frame: number | null = null;
  const cancelFrame = () => {
    if (frame !== null) cancelAnimationFrame(frame);
    frame = null;
  };
  const batch = {
    consume: (_updates: AgentMessageUpdate[]): void => {},
    enqueue(update: AgentMessageUpdate, immediate = false) {
      updates.push(update);
      if (immediate || document.visibilityState === "hidden") { batch.flush(); return; }
      frame ??= requestAnimationFrame(() => { frame = null; batch.flush(); });
    },
    flush() {
      cancelFrame();
      const pending = updates;
      updates = [];
      if (pending.length) batch.consume(pending);
    },
    clear() { cancelFrame(); updates = []; },
  };
  return batch;
}
