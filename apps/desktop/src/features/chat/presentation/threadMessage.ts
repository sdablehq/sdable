import type { ThreadMessageLike, ToolCallMessagePart } from "@assistant-ui/react";
import type { SessionEvent } from "../../../types/session";
import { PARTIAL_PLAN_NAME, PLAN_ACTIVITY_NAME, TOOL_ACTIVITY_NAME } from "../activityParts";
import type { PresentedGroup } from "./contract";

type ThreadJsonObject = ToolCallMessagePart["args"];
type ThreadJsonValue = ThreadJsonObject[string];
type ThreadPart = Exclude<ThreadMessageLike["content"], string>[number];

function parseJson(value: string | null): ThreadJsonObject {
  if (!value) return {};
  try {
    const parsed: unknown = JSON.parse(value);
    return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? parsed as ThreadJsonObject : { value: parsed as ThreadJsonValue };
  } catch {
    return { value };
  }
}

function legacyToolPart(event: SessionEvent) {
  const separator = event.content.indexOf(":");
  const kind = separator >= 0 ? event.content.slice(0, separator) : "Tool";
  const payload = parseJson(separator >= 0 ? event.content.slice(separator + 1).trim() : event.content);
  if (kind === "commandExecution" || kind === "command_execution") {
    return {
      type: "tool-call" as const,
      toolCallId: event.eventId,
      toolName: "Terminal",
      args: { command: payload.command, cwd: payload.cwd } as ThreadJsonObject,
      argsText: JSON.stringify({ command: payload.command, cwd: payload.cwd }),
      ...(payload.aggregatedOutput !== undefined ? { result: payload.aggregatedOutput } : {}),
    };
  }
  return {
    type: "tool-call" as const,
    toolCallId: event.eventId,
    toolName: kind || "Tool",
    args: payload,
    argsText: JSON.stringify(payload),
  };
}

function convertGroup(group: PresentedGroup): ThreadPart {
        if (group.kind === "planActivity") {
          const args = { plan: group.plan, items: group.items };
          return { type: "tool-call" as const, toolCallId: group.part.id, toolName: PLAN_ACTIVITY_NAME, args: args as unknown as ThreadJsonObject, argsText: "", result: {} };
        }
        if (group.kind === "agentActivity") {
          const args = { items: group.items, visibleItems: group.items, status: group.status,
            active: group.coverActive, hasDetail: group.detailCount > 0, cover: group.cover, staticCover: group.staticCover };
          const currentRunning = group.runningCount > 0;
          return {
            type: "tool-call" as const,
            toolCallId: group.id,
            toolName: TOOL_ACTIVITY_NAME,
            args: args as unknown as ThreadJsonObject,
            argsText: "",
            ...(group.status !== "running" && !currentRunning ? { result: { status: group.status } } : {}),
          };
        }
        const part = group.part;
        if (part.kind === "content") {
          return { type: "data", id: part.id, name: "sdable-content-block",
            data: { block: part.content ?? null } };
        }
        if (part.kind === "text" && !part.text && part.displayRanges?.text) {
          return { type: "data", id: part.id, name: "sdable-content-range",
            data: { partId: part.id, range: part.displayRanges.text } };
        }
        if (part.kind === "text") {
          const contentRange = part.displayRanges?.text;
          return { type: "text", text: part.text, providerMetadata: { sdable: { partId: part.id, ...(contentRange ? { contentRange: { ...contentRange } } : {}) } } };
        }
        if (part.kind === "plan") {
          const range = part.displayRanges?.arguments;
          if (range) return {
            type: "tool-call" as const,
            toolCallId: part.id,
            toolName: PARTIAL_PLAN_NAME,
            args: { range, prefix: part.arguments ?? "" } as unknown as ThreadJsonObject,
            argsText: JSON.stringify({ range }),
            result: {},
          };
          return {
            type: "tool-call" as const,
            toolCallId: part.id,
            toolName: "Plan",
            args: {},
            argsText: "{}",
            result: part.text,
          };
        }
        if (part.kind === "actionExecution") return {
          type: "tool-call" as const,
          toolCallId: part.id,
          toolName: "Sdable ActionExecution",
          args: {},
          argsText: "{}",
          result: part.actionExecutionId ?? "",
        };
        return {
          type: "tool-call" as const,
          toolCallId: part.id,
          toolName: part.toolName ?? "Tool",
          isError: part.status === "failed",
          providerMetadata: { sdable: { partStatus: part.status } },
          args: {},
          argsText: part.arguments ?? "",
          ...(part.result !== null || part.status === "failed" ? { result: part.result } : {}),
        };
}

const convertedGroups = new WeakMap<PresentedGroup, ReturnType<typeof convertGroup>>();

export function toThreadMessage(event: SessionEvent, groups: PresentedGroup[]) {
  const legacyTool = event.kind === "toolCall";
  const parts: ThreadPart[] = event.parts?.length
    ? groups.map((group) => {
        const cached = convertedGroups.get(group);
        if (cached) return cached;
        const converted = convertGroup(group);
        convertedGroups.set(group, converted);
        return converted;
      })
    : legacyTool
      ? [legacyToolPart(event)]
      : [{ type: "text" as const, text: event.content, providerMetadata: { sdable: { partId: event.eventId } } }];
  return {
    id: event.eventId,
    role: event.kind === "userMessage" || event.kind === "humanCommand" ? "user" as const : event.kind === "systemNotice" ? "system" as const : "assistant" as const,
    content: [...parts, ...(event.images ?? []).map(image => ({ type: "image" as const, image }))],
  };
}
