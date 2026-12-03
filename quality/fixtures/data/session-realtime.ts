import type { AgentInteractionRequest, PermissionAttention } from "../../../apps/desktop/src/types/agentInteraction.ts";
import type { AgentConnectionState } from "../../../apps/desktop/src/types/session.ts";
import type { SessionMessageQueue } from "../../../apps/desktop/src/lib/desktop.ts";

import type { SessionRealtimeSnapshot } from "../../../apps/desktop/src/types/sessionRealtime.ts";

export function sessionRealtimeSnapshot(options: {
  sessionId?: string | null;
  changeId?: string | null;
  interactions?: AgentInteractionRequest[];
  queue?: SessionMessageQueue;
  permissionAttention?: PermissionAttention[];
  connectionStates?: Record<string, AgentConnectionState>;
  sequence?: number;
  epoch?: string;
} = {}): SessionRealtimeSnapshot {
  const sessionId = options.sessionId ?? null;
  return {
    epoch: options.epoch ?? "fixture-epoch",
    sequence: options.sequence ?? 0,
    sessionId,
    changeId: options.changeId ?? null,
    queues: options.queue && sessionId
      ? [{ sessionId, queue: options.queue, steering: options.queue.steering ?? { supported: false, available: false }, retryTurnId: options.queue.retryTurnId ?? null }]
      : [],
    interactions: options.interactions ?? [],
    permissionAttention: options.permissionAttention ?? [],
    connectionStates: options.connectionStates ?? {},
  };
}
