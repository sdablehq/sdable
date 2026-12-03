import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import type { InvokeArgs } from "@tauri-apps/api/core";
import type { ProjectStore } from "../../../apps/desktop/src/state/project/projectStore.ts";
import type { SessionRealtimeScope } from "../../../apps/desktop/src/state/project/sessionRealtime.ts";
import type { SessionRealtimeKind } from "../../../apps/desktop/src/types/sessionRealtime.ts";
import { ipcArguments, stringArgument } from "./browser-ipc.ts";
import { sessionRealtimeSnapshot } from "../data/session-realtime.ts";

type SnapshotInput = NonNullable<Parameters<typeof sessionRealtimeSnapshot>[0]>;
type Identity = { projectId: string; sessionId: string | null; changeId: string | null };

export function mockSessionRealtimeHost(read: (identity: Identity) => SnapshotInput = () => ({})) {
  const sequences = new Map<string, number>();
  let respond: (command: string, args?: InvokeArgs) => unknown = () => undefined;
  mockIPC((command, payload) => {
    if (command !== "read_session_realtime_snapshot") return respond(command, payload);
    const args = ipcArguments(payload);
    const projectId = stringArgument(args, "projectId");
    const sessionId = typeof args.sessionId === "string" ? args.sessionId : null;
    const changeId = typeof args.changeId === "string" ? args.changeId : null;
    return sessionRealtimeSnapshot({
      ...read({ projectId, sessionId, changeId }),
      sessionId, changeId, sequence: sequences.get(projectId) ?? 0,
    });
  }, { shouldMockEvents: true });

  return {
    respondWith(handler: typeof respond) { respond = handler; },
    async publish(project: ProjectStore, scope: SessionRealtimeScope, kind: SessionRealtimeKind, payload: unknown) {
      const { projectId } = project;
      const sequence = (sequences.get(projectId) ?? 0) + 1;
      sequences.set(projectId, sequence);
      await emit("sdable-session-realtime", {
        epoch: "fixture-epoch", sequence, projectId, kind, payload,
        sessionId: scope.sessionId ?? null, changeId: scope.changeId ?? null, entityId: null,
      });
    },
  };
}
