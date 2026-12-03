import type { Locale } from "../../i18n/locales";
import { sdableToolResult } from "../../lib/agentToolResult";
import { sdableMcpToolName } from "../../lib/sdableMcpTool";
import type { SessionEvent } from "../../types/session";
import type { ThreadInsertion } from "./AssistantThread";

export function workRoundBlockerInsertions(
  events: readonly SessionEvent[], locale: Locale, open: (blockerId: string) => void,
): ThreadInsertion[] {
  const insertions: ThreadInsertion[] = [];
  const seen = new Set<string>();
  const label = locale === "zh-CN" ? "已报告阻塞" : "Blocker reported";
  for (const event of events) {
    if (event.kind !== "assistantMessage" || !event.eventId) continue;
    for (const part of event.parts) {
      if (!part.id || part.status !== "complete" || part.resultTruncated ||
          sdableMcpToolName(part) !== "sdable_report_blocker") continue;
      const receipt = sdableToolResult(part.result);
      if (receipt?.status !== "submitted" || !Array.isArray(receipt.interactionIds)) continue;
      const [first] = receipt.interactionIds;
      if (typeof first !== "string" || !first.startsWith("work-round-blocker:") || seen.has(first)) continue;
      seen.add(first);
      insertions.push({
        id: first,
        anchor: { assistantEventId: event.eventId, afterPartId: part.id },
        content: <div className="assistant-interaction-pill">
          <button type="button" data-turn-interaction className="assistant-work-round-blocker-pill" onClick={() => open(first)}>{label}</button>
        </div>,
      });
    }
  }
  return insertions;
}
