import { useRef } from "react";
import { turnMap } from "./sessionIndexInputs";
import { turnMapChanges } from "./sessionTurnMetadata";
import type { AgentTurn, SessionEvent } from "../../../types/session";

function sameItems<T>(previous: readonly T[], next: readonly T[]): boolean {
  return previous === next || (previous.length === next.length && previous.every((item, index) => item === next[index]));
}

export function useStableArray<T>(value: readonly T[]): readonly T[] {
  const stable = useRef(value);
  if (!sameItems(stable.current, value)) stable.current = value;
  return stable.current;
}

export function useDisplayEpoch(dependencies: readonly unknown[]): number {
  const state = useRef<{ dependencies: readonly unknown[]; epoch: number }>({ dependencies, epoch: 0 });
  if (dependencies.length !== state.current.dependencies.length
    || dependencies.some((value, index) => !Object.is(value, state.current.dependencies[index]))) {
    state.current = { dependencies, epoch: state.current.epoch + 1 };
  }
  return state.current.epoch;
}


export function editableInterruptedUserEventId(events: SessionEvent[]): string | null {
  const user = events.at(-2);
  const assistant = events.at(-1);
  if (user?.kind !== "userMessage"
    || assistant?.kind !== "assistantMessage"
    || assistant.interrupted !== true
    || !assistant.providerTurnId
    || assistant.parts.some((part) => part.kind === "toolCall" || part.kind === "actionExecution")) return null;
  return user.eventId;
}

export function useTurnLookup(turns: readonly AgentTurn[], turn: AgentTurn | null | undefined) {
  const ref = useRef<{ inputs: { turns: readonly AgentTurn[]; turn: AgentTurn | null | undefined }; map: Map<string, AgentTurn> } | null>(null);
  const inputs = { turns, turn };
  if (!ref.current) ref.current = { inputs, map: turnMap(inputs) };
  else if (ref.current.inputs.turns !== turns || ref.current.inputs.turn !== turn) {
    for (const [owner, value] of turnMapChanges(ref.current.inputs, inputs, ref.current.map)) {
      if (value) ref.current.map.set(owner, value); else ref.current.map.delete(owner);
    }
    ref.current.inputs = inputs;
  }
  return ref.current.map;
}
