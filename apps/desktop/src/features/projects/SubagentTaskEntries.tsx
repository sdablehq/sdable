import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { isNotAdmitted } from "../../lib/errors";
import { agentTurnStateLabels, enumLabel } from "../../i18n/enumLabels";
import type { Locale } from "../../i18n/locales";
import type { PermissionAttention } from "../../types/agentInteraction";
import type { AgentSession, AgentTurn } from "../../types/session";
import { CompactSubagentEntries, type CompactSubagentEntry } from "./CompactSubagentEntries";
import type { SubagentDelegationState, SubagentTaskRecord } from "./subagentDelegationPresentation";
import type { useAgentTurns } from "./useAgentTurns";

export function taskStateUnknown(state: SubagentDelegationState) {
  return !state.error && (!state.status || state.outcome === "unknown" || (state.status === "completed" && state.outcome !== "completed"));
}

export function taskStatus(state: SubagentDelegationState, waiting: boolean, locale: Locale): Required<Pick<CompactSubagentEntry, "statusLabel" | "tone">> {
  const zh = locale === "zh-CN";
  if (waiting) return { statusLabel: zh ? "等待 Human" : "Awaiting Human", tone: "waiting" };
  if (state.error || state.status === "failed") return { statusLabel: zh ? "执行失败" : "Execution failed", tone: "failed" };
  if (taskStateUnknown(state)) return { statusLabel: !state.status && !state.outcome
    ? zh ? "执行尚未确认" : "Execution unconfirmed" : zh ? "执行结果未知" : "Outcome unknown", tone: "unknown" };
  return { statusLabel: enumLabel(agentTurnStateLabels, state.status!, locale), tone: "normal" };
}

type Props = {
  parentSessionId: string;
  child: AgentSession;
  tasks: SubagentTaskRecord[];
  reads: ReturnType<typeof useAgentTurns>;
  locale: Locale;
  permissionAttention: readonly PermissionAttention[];
  expanded: boolean;
  onExpandedChange: (value: boolean) => void;
  onOpen: () => void;
  unboundStopRequested: boolean;
};

export function SubagentTaskEntries(props: Props) {
  const { child, locale, reads, tasks } = props;
  const zh = locale === "zh-CN";
  const waiting = props.permissionAttention.some(item => item.sessionId === child.id && item.parentSessionId === props.parentSessionId);
  const failed = tasks.some(task => task.state.error || task.state.status === "failed");
  const labels = [...new Set(tasks.map(task => taskStatus(task.state, false, locale).statusLabel))];
  if (!tasks.length) labels.push(zh ? "任务轮次尚未确认" : "Task round unconfirmed");
  if (waiting) labels.unshift(zh ? "会话等待 Human" : "Conversation awaiting Human");
  if (child.lastError) labels.push(zh ? "会话错误" : "Conversation error");
  if (reads.errors[child.id]) labels.push(isNotAdmitted(reads.errors[child.id]!) ? zh ? "状态读取未执行" : "Status read not executed" : zh ? "状态读取失败" : "Status read failed");
  return <CompactSubagentEntries id={`subagent:${child.id}`} entries={[{
    id: child.id, name: child.title ?? child.delegatedTask ?? child.id,
    kindLabel: zh ? "普通委派" : "Delegation", statusLabel: labels.join(" · "),
    tone: waiting ? "waiting" : failed || child.lastError ? "failed" : tasks.some(task => taskStateUnknown(task.state)) || !tasks.length || reads.errors[child.id] ? "unknown" : "normal",
    onOpen: props.onOpen,
    details: <>
      <p>{child.delegatedTask}</p><small>{child.adapter}{child.model ? ` · ${child.model}` : ""}</small>
      {waiting && <p>{zh ? "当前待处理事项请返回父会话处理；不代表历史任务轮次的状态。" : "Handle the pending request in the parent conversation; it does not identify a historical task state."}</p>}
      {props.unboundStopRequested && <p>{zh ? "已请求停止；目标轮次未知，不代表已经停止。" : "Stop requested; the target round is unknown. This does not establish that execution stopped."}</p>}
      {child.lastError && <div><small>{zh ? "会话诊断" : "Conversation diagnostic"}</small><ErrorProjection error={child.lastError} locale={locale} compact /></div>}
      <SubagentTurnReadStatus childId={child.id} reads={reads} locale={locale} />
      {!tasks.length && <p>{zh ? "原调用和精确任务轮次尚不可读；会话入口不代表执行已经开始或完成。" : "The original call and exact task rounds are not readable yet; the conversation link does not establish execution."}</p>}
      <ol className="subagent-task-rounds">{tasks.map(task => {
        const turn = reads.turns.find(item => item.id === task.turnId && item.sessionId === child.id);
        const attention = props.permissionAttention.some(item => item.parentSessionId === props.parentSessionId && item.sessionId === child.id && item.turnId === task.turnId);
        const status = taskStatus(task.state, attention, locale);
        const callGroups = new Map<string, typeof task.calls>();
        for (const call of task.calls) {
          const key = JSON.stringify([call.kind, call.task]);
          callGroups.set(key, [...(callGroups.get(key) ?? []), call]);
        }
        return <li key={task.id} data-child-turn-id={task.turnId}>
          <strong data-tone={status.tone}>{status.statusLabel}</strong>
          {task.stopRequested && <small>{zh ? " · 已请求停止" : " · Stop requested"}</small>}
          <small className="subagent-task-rounds__identity">{task.turnId}</small>
          {callGroups.size ? [...callGroups].map(([key, calls]) => <div key={key}>
            <p>{calls[0]!.task}</p><small>{calls[0]!.kind === "create" ? zh ? "初始委派" : "Initial task" : zh ? "跟进任务" : "Follow-up"}</small>
            <details><summary>{zh ? "原调用来源" : "Original call"}</summary>{calls.map(call => <div key={JSON.stringify(call.anchor)}><p>{call.anchor.assistantEventId}</p><p>{call.anchor.afterPartId}</p></div>)}</details>
          </div>) : <p>{zh ? "原调用位置或任务内容尚不可读；保留已知轮次事实。" : "The original call or task is not readable; the known Turn facts remain available."}</p>}
          <TurnModel turn={turn} />
          {task.state.error && <ErrorProjection error={task.state.error} locale={locale} compact />}
          {task.diagnostics.filter(error => error !== task.state.error).map(error => <ErrorProjection key={error} error={error} locale={locale} compact />)}
        </li>;
      })}</ol>
    </>,
  }]} locale={locale} expanded={props.expanded} onExpandedChange={props.onExpandedChange} />;
}

export function SubagentTurnReadStatus({ childId, reads, locale }: { childId: string; reads: ReturnType<typeof useAgentTurns>; locale: Locale }) {
  const error = reads.errors[childId];
  return <>
    {reads.loading[childId] && <small role="status">{locale === "zh-CN" ? "正在读取执行状态…" : "Reading activity…"}</small>}
    {error && <div><ErrorProjection error={error} locale={locale} compact /><ActionButton purpose="assist" type="button" onClick={() => reads.retry(childId)}>{locale === "zh-CN" ? "重新读取执行状态" : "Read activity again"}</ActionButton></div>}
  </>;
}

function TurnModel({ turn }: { turn: AgentTurn | undefined }) {
  return turn?.model ? <small>{turn.model}</small> : null;
}
