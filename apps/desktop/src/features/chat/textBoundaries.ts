import type { AgentContentRangeRef, SessionMessagePart, SteeringBoundary } from "../../types/session";

export function partBoundary(part: SessionMessagePart): SteeringBoundary["parts"][number] {
  return { partId: part.id, textOffsetUtf16: typeof part.text === "string" ? part.text.length : 0 };
}

const originalRanges = new WeakMap<AgentContentRangeRef, { range: AgentContentRangeRef; prefix: string }>();

export function selectContentRange(range: AgentContentRangeRef, prefix: string, selection: NonNullable<AgentContentRangeRef["selection"]>): AgentContentRangeRef {
  const selected = { ...range, selection };
  originalRanges.set(selected, originalRanges.get(range) ?? { range, prefix });
  return selected;
}

export function originalContentRange(range: AgentContentRangeRef, prefix: string) {
  return originalRanges.get(range) ?? { range, prefix };
}
