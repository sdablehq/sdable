import { useEffect, useRef, useState } from "react";
import type { ProjectStore } from "../../state/project/projectStore";
import type { BoardChange } from "../../types/change";
import type { ChangeLifecycleOperation, ChangeLifecycleOperationMap } from "./changeLifecycle";
import { commandOutcomeIsUnknown, isNotAdmitted } from "../../lib/errors";
import { reportError } from "../../lib/errorReporting";
import type { CardActionFeedback, CardActionProblem } from "./cardActionFeedback";

export type CardActionRun = (change: BoardChange, stillNeeded: () => boolean, feedback: CardActionFeedback) => void | Promise<void>;

export type CardActionBlock = { change: BoardChange; operation: ChangeLifecycleOperation; problem: CardActionProblem };

export function useCardPreparation(scope: ProjectStore, scopeIdentity: string) {
  const [pending, setPending] = useState<ChangeLifecycleOperationMap>({});
  const [blocks, setBlocks] = useState<CardActionBlock[]>([]);
  const active = useRef(new Map<string, symbol>());
  const identity = useRef(scopeIdentity);
  identity.current = scopeIdentity;
  useEffect(() => () => { active.current.clear(); setPending({}); setBlocks([]); }, [scope, scopeIdentity]);
  function showBlock(change: BoardChange, operation: ChangeLifecycleOperation, problem: CardActionProblem) {
    if (identity.current === scopeIdentity && scope.projectId === change.projectId) {
      setBlocks(previous => [...previous.filter(block => block.change.id !== change.id), { change, operation, problem }]);
    }
  }
  async function prepare(change: BoardChange, operation: "approveAndRun" | "accept", run: CardActionRun) {
    if (change.projectId !== scope.projectId || active.current.has(change.id)) return;
    const token = Symbol();
    const origin = identity.current;
    active.current.set(change.id, token);
    setPending(previous => ({ ...previous, [change.id]: operation }));
    setBlocks(previous => previous.filter(block => block.change.id !== change.id));
    const stillNeeded = () => identity.current === origin && active.current.get(change.id) === token;
    const feedback: CardActionFeedback = problem => {
      if (stillNeeded()) showBlock(change, operation, problem);
    };
    try {
      await run(change, stillNeeded, feedback);
    } catch (reason) {
      if (isNotAdmitted(reason) || commandOutcomeIsUnknown(reason)) reportError(reason);
      else feedback({ kind: "failure", reason });
    } finally {
      if (active.current.get(change.id) === token) {
        active.current.delete(change.id);
        setPending(previous => { const next = { ...previous }; delete next[change.id]; return next; });
      }
    }
  }
  return { prepare, pending, showBlock, block: blocks[0] ?? null, dismissBlock: () => setBlocks(previous => previous.slice(1)) };
}
