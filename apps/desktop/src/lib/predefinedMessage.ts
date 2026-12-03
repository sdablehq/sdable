import type { PredefinedMessage, SessionEvent, SessionMessagePart } from "../types/session";

export type PredefinedHumanInput = { text: string; taskBytes?: number };

export function predefinedMessageFields(message: PredefinedMessage, eventId: string, humanInput?: PredefinedHumanInput): { content: string; parts: SessionMessagePart[] } {
  const task: SessionMessagePart = { id: `${eventId}:task`, kind: "text", text: message.content, toolName: null,
    arguments: null, argumentsTruncated: false, result: null, resultTruncated: false,
    actionExecutionId: null, status: "complete" };
  if (!humanInput) return { content: message.title, parts: [task] };
  const human = { ...task, id: `${eventId}:human`, text: humanInput.text };
  if (humanInput.taskBytes !== undefined) {
    task.text = new TextDecoder().decode(new TextEncoder().encode(message.content).subarray(0, humanInput.taskBytes));
    task.arguments = message.content;
  }
  return { content: message.title, parts: [task, human] };
}

export function inputMessageContent(event?: SessionEvent): string {
  const text = event?.source === "sdable" || event?.source === "delegated"
    ? event.parts.filter(part => part.kind === "text") : [];
  const task = text.find(part => part.id === `${event?.eventId}:task`);
  if (text.some(part => part.id === `${event?.eventId}:human`)) return task?.arguments ?? task?.text ?? "";
  return text.length ? text.map(part => part.text).join("\n\n") : event?.content ?? "";
}
