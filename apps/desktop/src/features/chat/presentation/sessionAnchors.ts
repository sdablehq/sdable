import { responseAnchor, type InteractionTimelineIndex, type projectGovernanceTimeline } from "../interactionTimeline";
import type { SessionPresentationInputs } from "./sessionIndexInputs";

export function collectSessionAnchors(interaction: InteractionTimelineIndex,
  governance: ReturnType<typeof projectGovernanceTimeline>, inputs: SessionPresentationInputs) {
  const response = new Set(interaction.cuts.responseEvents.keys());
  const steering = new Set(interaction.cuts.steering.keys());
  const external = new Set([...response, ...steering]);
  for (const event of governance.unplaced) {
    const anchor = responseAnchor(event);
    if (anchor) external.add(anchor.assistantEventId);
  }
  for (const event of inputs.events) {
    const anchor = responseAnchor(event);
    if (anchor) { response.add(anchor.assistantEventId); external.add(anchor.assistantEventId); }
    const boundary = event.steeringBoundary;
    if (boundary) { steering.add(boundary.assistantEventId); external.add(boundary.assistantEventId); }
  }
  return { response, steering, external };
}
