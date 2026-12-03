import type { PartRenderer } from "./AssistantProcessParts";
import type { AgentContentRangeRef, AgentTurn, SessionContentBlock, SessionEvent, SessionMessagePart } from "../../types/session";
import type { ActionExecution } from "../../types/action";
import { locales, type Locale } from "../../i18n/locales";
import { AssistantActivity, type AssistantActivityProps } from "./AssistantActivity";
import { AssistantContentBlock } from "./AssistantContentBlock";
import { AssistantPlanActivity } from "./AssistantPlanActivity";
import { AssistantMarkdown } from "./AssistantMarkdown";
import { AssistantLongText } from "./AssistantLongContent";
import { AssistantTool } from "./AssistantTool";
import { ActionExecutionCard } from "./ActionExecutionCard";
import { showDefinitionExecution } from "./definitionExecutionPresentation";
import { PARTIAL_PLAN_NAME, PLAN_ACTIVITY_NAME, TOOL_ACTIVITY_NAME } from "./activityParts";
import { setViewChoice, type ChatViewState } from "./presentation/viewState";

export function AssistantOutputPart({ part, ownerEventId, ownerEvent, messageTurn, runningEventId,
  activeOwner, sessionId, locale, composerIdentity, activityDisclosureScope, executionByPartId,
  partById, processIds, processExpanded, planLabel, toolRunningLabel, toolCompleteLabel, titlePaused, onActionExecutionNext }: {
  part: Parameters<PartRenderer>[0]["part"];
  ownerEventId: string;
  ownerEvent: SessionEvent | undefined;
  messageTurn: AgentTurn | null | undefined;
  runningEventId: string | null;
  activeOwner: string | null;
  sessionId: string | undefined;
  locale: Locale;
  composerIdentity: string;
  activityDisclosureScope: ChatViewState;
  executionByPartId: ReadonlyMap<string, ActionExecution | undefined>;
  partById: ReadonlyMap<string, SessionMessagePart>;
  processIds: ReadonlySet<string>;
  processExpanded: boolean;
  planLabel: string;
  toolRunningLabel: string;
  toolCompleteLabel: string;
  titlePaused: boolean;
  onActionExecutionNext: ((execution: ActionExecution) => void) | undefined;
}) {
  const activityCopy = locales[locale];
  if (part.type === "data" && part.name === "sdable-content-range") {
    const info = part.data as { range: AgentContentRangeRef };
    return <AssistantLongText sessionId={sessionId} range={info.range} prefix="" generating={false} locale={locale} />;
  }
  if (part.type === "data" && part.name === "sdable-content-block") {
    const info = part.data as { block: SessionContentBlock | null };
    return info.block ? <AssistantContentBlock block={info.block} locale={locale} /> : null;
  }
  if (part.type === "text") {
    const generating = ownerEventId === runningEventId && messageTurn?.phase !== "terminal" && !ownerEvent?.interrupted && (ownerEvent?.parts.some(source => source.id === part.providerMetadata?.sdable?.partId && source.status === "running") ?? false);
    const contentRange = part.providerMetadata?.sdable?.contentRange as AgentContentRangeRef | undefined;
    if (!contentRange && ownerEventId === activeOwner && !part.text.trim()) return null;
    if (contentRange) return <AssistantLongText sessionId={sessionId} range={contentRange} prefix={part.text} generating={generating} locale={locale} />;
    return <AssistantMarkdown generating={generating} />;
  }
  if (part.type === "tool-call" && part.toolName === PARTIAL_PLAN_NAME) {
    const info = part.args as unknown as { range: AgentContentRangeRef; prefix: string };
    return <AssistantLongText sessionId={sessionId} range={info.range} prefix={info.prefix}
      generating={false} locale={locale} formatMarkdown={false} />;
  }
  if (part.type === "tool-call" && executionByPartId.has(part.toolCallId)) return showDefinitionExecution(ownerEventId, executionByPartId.get(part.toolCallId)) ? <ActionExecutionCard execution={executionByPartId.get(part.toolCallId)} locale={locale} onNextAction={onActionExecutionNext} /> : null;
  if (part.type === "tool-call" && (part.toolName === TOOL_ACTIVITY_NAME || part.toolName === PLAN_ACTIVITY_NAME)) {
    const groupKey = `${ownerEventId}\u0000${part.toolCallId}`;
    const itemKey = (id: string) => `${ownerEventId}\u0000${id}`;
    const disclosure: NonNullable<AssistantActivityProps["disclosure"]> = {
      groupOpen: () => activityDisclosureScope.groups.get(groupKey) ?? false,
      setGroupOpen: (open) => { setViewChoice(activityDisclosureScope.groups, groupKey, open); },
      itemOpen: (id) => activityDisclosureScope.items.get(itemKey(id)) ?? false,
      setItemOpen: (id, open) => { setViewChoice(activityDisclosureScope.items, itemKey(id), open); },
    };
    const key = `${composerIdentity}\u0000${sessionId ?? ""}\u0000${groupKey}`;
    return part.toolName === PLAN_ACTIVITY_NAME
      ? <AssistantPlanActivity key={key} {...part} sessionId={sessionId} copy={activityCopy} planLabel={planLabel} disclosure={disclosure} />
      : <AssistantActivity key={key} {...part} sessionId={sessionId} locale={locale} copy={activityCopy}
        processExpanded={processExpanded && processIds.has(part.toolCallId)} disclosure={disclosure} titlePaused={titlePaused} />;
  }
  if (part.type === "tool-call") {
    const toolKey = JSON.stringify([ownerEventId, part.toolCallId]);
    return <AssistantTool {...part} sessionId={sessionId} copy={locales[locale]} locale={locale}
      partStatus={partById.get(part.toolCallId)?.status}
      toolData={partById.get(part.toolCallId)?.toolData}
      ranges={partById.get(part.toolCallId)?.displayRanges}
      disclosure={{
        get: () => activityDisclosureScope.tools.get(toolKey) ?? false,
        set: open => { setViewChoice(activityDisclosureScope.tools, toolKey, open); },
      }}
      runningLabel={part.toolName === "Plan" ? planLabel : toolRunningLabel}
      completeLabel={part.toolName === "Plan" ? planLabel : toolCompleteLabel}
      active={!titlePaused && ownerEventId === runningEventId && messageTurn?.phase !== "terminal" && !ownerEvent?.interrupted} />;
  }
  return null;
}
