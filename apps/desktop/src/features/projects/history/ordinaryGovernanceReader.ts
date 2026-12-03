import { listAgentEvents } from "../../../lib/desktop";
import { toAppResponseError } from "../../../lib/errors";
import { publishHistory } from "../../../state/project/sessionState";
import type { ProjectStore } from "../../../state/project/projectStore";
import {
  disposeHistorySubscriptions, historyOwnerCurrent, holdHistoryRead, mergeOrdinaryGovernance,
  ordinaryGovernance, recordSubscriptionFailure, withSubscriptionFailure, type HistoryRuntime,
} from "./historyReader";

export function readOrdinaryGovernance(project: ProjectStore, owner: HistoryRuntime): Promise<void> {
  const { session, enabled } = owner.argsRef.current;
  if (!enabled || !session || !owner.users || !historyOwnerCurrent(project, owner)) return Promise.resolve();
  owner.ordinaryDirty = true;
  if (owner.ordinaryRequest) return owner.ordinaryRequest;
  const release = holdHistoryRead(project, owner);
  const current = () => historyOwnerCurrent(project, owner) && owner.argsRef.current.session?.id === session.id;
  owner.ordinaryRequest = Promise.resolve().then(async () => {
    try {
      do {
        owner.ordinaryDirty = false;
        try {
          const page = await listAgentEvents(session.id, null, 50, false, false, false);
          if (!current()) return;
          publishHistory(project, owner.key, snapshot => withSubscriptionFailure(owner, { ...snapshot,
            governanceEvents: mergeOrdinaryGovernance(snapshot.governanceEvents, page.governanceEvents.filter(ordinaryGovernance))
              .sort((left, right) => left.sequence - right.sequence),
          }), owner.initialSnapshot);
          if (owner.users && page.governanceReadThroughSequence !== null) {
            void owner.argsRef.current.onGovernanceRead(session, page.governanceReadThroughSequence);
          }
        } catch (reason) {
          if (!current()) return;
          recordSubscriptionFailure(project, owner, toAppResponseError(reason, "Unable to read governance events"));
          disposeHistorySubscriptions(project, owner);
          return;
        }
      } while (owner.ordinaryDirty && owner.users && current());
    } finally {
      owner.ordinaryRequest = null;
      release();
    }
  });
  return owner.ordinaryRequest;
}
