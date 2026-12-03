import type { ProjectStore } from "../../../state/project/projectStore";
import { historyIdentity, publishHistory } from "../../../state/project/sessionState";
import type { AgentContentRangeRef, SessionEvent } from "../../../types/session";
import { sameContentRange } from "./messageSnapshotMerge";
import { chatEventPosition } from "./projectionIndex";

export function orderedInputImages(inline: readonly string[], ranges: readonly AgentContentRangeRef[], ranged: readonly (string | undefined)[]) {
  const images = [...inline];
  for (const [i, range] of ranges.entries()) {
    const image = ranged[i];
    if (image !== undefined) images.splice(range.index ?? images.length, 0, image);
  }
  return images;
}

type LoadedInputField = { range: AgentContentRangeRef; text: string } | { ranges: AgentContentRangeRef[]; images: string[] };

function applyLoadedField(current: SessionEvent, field: LoadedInputField): SessionEvent | undefined {
  if ("images" in field) {
    const ranges = current.imageRanges;
    if (ranges?.length !== field.ranges.length || !field.ranges.every((range, i) => sameContentRange(ranges[i], range))) return;
    const { imageRanges: _loaded, ...event } = current;
    return { ...event, images: field.images };
  }
  if (field.range.field === "content") {
    if (!sameContentRange(current.contentRange, field.range)) return;
    const { contentRange: _loaded, ...event } = current;
    return { ...event, content: field.text };
  }
  const index = current.parts.findIndex(part => sameContentRange(part.displayRanges?.text, field.range));
  const part = current.parts[index];
  if (!part) return;
  const displayRanges = { ...part.displayRanges };
  delete displayRanges.text;
  const parts = current.parts.slice();
  parts[index] = { ...part, text: field.text, displayRanges };
  return { ...current, parts };
}

export function completeInputPreview(project: ProjectStore, sessionId: string, eventId: string, field: LoadedInputField) {
  const key = historyIdentity({ id: sessionId });
  const history = project.store.getState().sessions.histories[key];
  if (!history) return;
  const index = chatEventPosition(history.events, eventId);
  if (index === undefined) return;
  const current = history.events.at(index);
  const next = current && applyLoadedField(current, field);
  if (!next) return;
  const events = history.events.slice();
  events[index] = next;
  publishHistory(project, key, snapshot => ({ ...snapshot, events }));
}
