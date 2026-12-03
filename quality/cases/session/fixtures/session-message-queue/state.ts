import type {
  QueuedSessionMessage,
  SessionMessageInput,
  SessionMessageQueue,
} from "@desktop/lib/desktop";

export type QueueFixtureCall = {
  command: string;
  args?: Record<string, unknown>;
};

export interface QueueFixtureState {
  calls: QueueFixtureCall[];
  reject: boolean;
  hold: boolean;
  loseReceipt: boolean;
  running: boolean;
  inputs: QueuedSessionMessage[];
  paused: boolean;
  queueEventHandler: (event: { payload: unknown }) => void;
  queueError: string | null;
  steering: NonNullable<SessionMessageQueue["steering"]>;
  pauseReason: SessionMessageQueue["pauseReason"];
  release: () => void;
  steerResult: "injected" | "idle" | "unknown";
  refresh: () => void;
  copiedError: string;
  deliveries: { turnId: string; input: SessionMessageInput }[];
}
