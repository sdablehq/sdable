import type { AgentInteractionRequest } from "../../../types/agentInteraction";
import type { AgentTurn, SessionEvent } from "../../../types/session";
import { presentationEventsChanges } from "../../projects/chatEventProjection";
import { interactionSourceAnchor, type MessageAnchor } from "../interactionTimeline";

type PlacedInteraction = { request: AgentInteractionRequest; anchor: MessageAnchor };
type Inputs = {
  sessionId: string | undefined;
  requests: readonly AgentInteractionRequest[];
  events: SessionEvent[];
  turns: readonly AgentTurn[];
  turn: AgentTurn | null | undefined;
};

export class InteractionAnchorOwner {
  private inputs: Inputs | null = null;
  private sources = new Map<string, AgentInteractionRequest[]>();
  private placed = new Map<string, PlacedInteraction>();
  private projection: readonly PlacedInteraction[] = [];

  update(inputs: Inputs): readonly PlacedInteraction[] {
    const previous = this.inputs;
    this.inputs = inputs;
    const relationshipsChanged = previous?.requests !== inputs.requests
      || previous?.sessionId !== inputs.sessionId || previous.turns !== inputs.turns
      || previous.turn?.id !== inputs.turn?.id || previous.turn?.eventId !== inputs.turn?.eventId
      || previous.turn?.sessionId !== inputs.turn?.sessionId;
    if (relationshipsChanged) {
      this.sources.clear();
      this.placed.clear();
      for (const request of inputs.requests) {
        const source = request.sourceAnchor?.assistantEventId;
        if (!source) continue;
        const requests = this.sources.get(source) ?? [];
        requests.push(request);
        this.sources.set(source, requests);
      }
    }
    const changes = previous?.events === inputs.events ? [] : presentationEventsChanges(inputs.events);
    const sources = relationshipsChanged || (previous?.events !== inputs.events && !changes.length)
      ? [...this.sources.keys()]
      : changes.filter(change => this.sources.has(change.eventId)
        && (change.appended || change.partIdsChanged || change.partCountChanged)).map(change => change.eventId);
    if (!sources.length) {
      if (!this.placed.size && this.projection.length) this.projection = [];
      return this.projection;
    }

    const turns = inputs.turn ? [...inputs.turns.filter(turn => turn.id !== inputs.turn?.id), inputs.turn] : inputs.turns;
    for (const source of sources) {
      for (const request of this.sources.get(source) ?? []) {
        const anchor = interactionSourceAnchor(request, inputs.sessionId, inputs.events, turns);
        if (anchor) this.placed.set(request.requestId, { request, anchor });
        else this.placed.delete(request.requestId);
      }
    }
    const next = [...this.placed.values()];
    if (next.length !== this.projection.length || next.some((item, index) => {
      const prior = this.projection[index]!;
      return item.request !== prior.request || item.anchor.assistantEventId !== prior.anchor.assistantEventId
        || item.anchor.afterPartId !== prior.anchor.afterPartId;
    })) this.projection = next;
    return this.projection;
  }
}
