import { listAgentTurns, listSessionMessages } from "../../lib/desktop";
import type { EditRequest } from "../../state/workspace/experimentPreview";
import type { WorkspaceStore } from "../../state/workspace/workspaceStore";

const latestRead = new WeakMap<EditRequest, symbol>();

export function inFlight(entry: EditRequest) {
  return entry.phase === "sending" || entry.phase === "sent" || entry.phase === "running";
}

async function readPhase(entry: EditRequest, session: string, fallback: EditRequest["phase"]) {
  if (!entry.turnId) return fallback;
  try {
    const turns = await listAgentTurns(session);
    const turn = turns.find((item) => item.id === entry.turnId);
    if (turn) return turn.phase === "terminal" ? "finished" : "running";
    if (session === entry.origin) {
      const queue = await listSessionMessages(session);
      const message = queue.messages.find((item) => item.turnId === entry.turnId);
      if (message?.state === "removed") return "finished";
      if (message?.state === "uncertain") return "unknown";
      if (message && message.state !== "dispatched") return "sent";
    }
    return fallback;
  } catch {
    return fallback;
  }
}

export async function refreshEdit(
  owner: WorkspaceStore,
  project: string,
  id: string,
  entry: EditRequest,
  fallback: EditRequest["phase"],
) {
  if (!entry.session || entry.phase === "finished" || (entry.phase === "unknown" && !entry.turnId)) return;
  const read = Symbol();
  latestRead.set(entry, read);
  const phase = await readPhase(entry, entry.session, fallback);
  if (latestRead.get(entry) !== read || phase === entry.phase) return;
  owner.updatePreview(project, (state) =>
    state.requests[id] === entry
      ? { ...state, requests: { ...state.requests, [id]: { ...entry, phase } } }
      : state,
  );
}

export function observeEditTurn(owner: WorkspaceStore, project: string, session: string, running: boolean) {
  for (const [id, entry] of Object.entries(owner.read(project).preview.requests)) {
    if (entry?.session === session) void refreshEdit(owner, project, id, entry, running ? "running" : "finished");
  }
}
