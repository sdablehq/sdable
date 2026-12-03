import assert from "node:assert/strict";
import { test } from "vitest";
import { projectEvent } from "../../../apps/desktop/src/features/chat/presentation/projectEvent.ts";

test("Agent replay projects raw incomplete parts without promoting message or error status", async () => {
  const { toThreadMessage } = await import("../../../apps/desktop/src/features/chat/AssistantThread.tsx");
  const failed = { id: "failed", kind: "toolCall", status: "incomplete", text: "", toolName: "Read file '<isolated-workspace>/old-note.txt'", toolData: { name: "exec_command", kind: "read" }, arguments: null, result: JSON.stringify({ exit_code: 1, formatted_output: "cat: old-note.txt: No such file or directory" }) };
  const recovered = { id: "recovered", kind: "toolCall", status: "complete", text: "", toolName: "Read recovered note", toolData: { name: "exec_command", kind: "read" }, arguments: null, result: "recovered marker" };
  const replay = { eventId: "provider-history:1", sequence: 1, kind: "assistantMessage", content: "recovered marker", parts: [failed, recovered] };
  const projected = projectEvent(replay as never, undefined, "codex", false);
  const message: any = toThreadMessage(replay as never, projected.groups);
  assert.equal(message.status, undefined);
  assert.equal(message.content.some((part: { isError?: boolean }) => part.isError), false);
  const activity = message.content.find((part: { toolName?: string }) => part.toolName === "Sdable Tool Activity");
  assert.ok(activity);
  assert.equal((activity as any).result.status, "incomplete");
  const projectedParts = (activity as any).args.items;
  assert.equal(projectedParts.find((part: { id: string }) => part.id === "failed").status, "incomplete");
  assert.equal(projectedParts.find((part: { id: string }) => part.id === "recovered").status, "complete");
  assert.match(projectedParts.find((part: { id: string }) => part.id === "failed").result, /No such file or directory/);

  const active = { ...replay, parts: [failed, { ...recovered, id: "current", status: "running" }] };
  const activeProjected = projectEvent(active as never, undefined, "codex", true);
  const activeMessage: any = toThreadMessage(active as never, activeProjected.groups);
  assert.equal(activeMessage.content.some((part: { isError?: boolean }) => part.isError), false);
  const activeActivity = activeMessage.content.find((part: { toolName?: string }) => part.toolName === "Sdable Tool Activity");
  assert.ok(activeActivity);
  assert.equal((activeActivity as any).result, undefined);
  assert.equal((activeActivity as any).args.items.find((part: { id: string }) => part.id === "failed").status, "incomplete");
  assert.equal((activeActivity as any).args.items.find((part: { id: string }) => part.id === "current").status, "running");
});
