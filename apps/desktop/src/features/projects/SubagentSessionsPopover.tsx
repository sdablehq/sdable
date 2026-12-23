import { ConversationIcon } from "../../components/ui/icons";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { createPortal } from "react-dom";
import { useSessionViewHost } from "../chat/ChatWorkspace";
import { useLayoutEffect, useMemo, useRef, useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { ActionButton } from "../../components/ui/ActionButton";
import { isNotAdmitted } from "../../lib/errors";
import type { Locale } from "../../i18n/locales";
import type { PermissionAttention } from "../../types/agentInteraction";
import type { AgentSession, SessionEvent } from "../../types/session";
import { relatedSubagentSessions, subagentStopRequests, subagentTaskRecords } from "./subagentDelegationPresentation";
import { SubagentTaskEntries, taskStateUnknown } from "./SubagentTaskEntries";
import { useAgentTurns } from "./useAgentTurns";
import "./SubagentSessionsPopover.scss";

export type SubagentSessionsPopoverProps = {
  session: AgentSession | null;
  sessions: AgentSession[];
  events: SessionEvent[];
  governanceEvents: SessionEvent[];
  locale: Locale;
  permissionAttention?: readonly PermissionAttention[];
  onOpenSubagent: (session: AgentSession) => void;
  active: boolean;
};

export function SubagentSessionsPopover(props: SubagentSessionsPopoverProps) {
  const host = useSessionViewHost("subsessions");
  const retainedHost = useRef<HTMLDivElement | null>(null);
  if (host) retainedHost.current = host;
  const { session, sessions, locale, active } = props;
  const visibleActive = active && Boolean(host);
  const zh = locale === "zh-CN";
  const children = useMemo(() => relatedSubagentSessions(session, sessions), [session, sessions]);
  const [open, setOpen] = useState(false);
  const [visibleCount, setVisibleCount] = useState(10);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const visible = children.slice(0, visibleCount);
  const refreshKey = visible.map(child => `${child.id}:${child.revision}`).join("|");
  const reads = useAgentTurns(visibleActive ? visible.map(child => child.id) : [], refreshKey, zh ? "无法读取子会话执行状态" : "Could not read child conversation activity", session?.projectId ?? null);
  const tasks = useMemo(() => session ? subagentTaskRecords(session.id, children, props.events, props.governanceEvents, reads.turns) : [],
    [session, children, props.events, props.governanceEvents, reads.turns]);
  const stopRequests = session ? subagentStopRequests(session.id, children.map(child => child.id), props.governanceEvents) : [];
  const attention = props.permissionAttention ?? [];
  const panel = useRef<HTMLDivElement>(null);
  const scrollTop = useRef(0);
  const readingFocus = useRef<HTMLElement | null>(null);
  useLayoutEffect(() => {
    if (visibleActive && open && panel.current) panel.current.scrollTop = scrollTop.current;
  }, [visibleActive, open]);
  const popup = usePopupContainer();
  if (!retainedHost.current || !session || !children.length) return null;
  const waiting = children.filter(child => attention.some(item => item.parentSessionId === session.id && item.sessionId === child.id)).length;
  const failed = children.filter(child => child.lastError
    || reads.turns.some(turn => turn.sessionId === child.id && (turn.error || turn.status === "failed"))
    || tasks.some(task => task.sessionId === child.id && (task.state.error || task.state.status === "failed"))).length;
  const unknown = children.filter(child => !tasks.some(task => task.sessionId === child.id) || tasks.some(task => task.sessionId === child.id && taskStateUnknown(task.state))).length;
  const readFailed = children.filter(child => reads.errors[child.id] && !isNotAdmitted(reads.errors[child.id]!)).length;
  const readNotExecuted = children.filter(child => reads.errors[child.id] && isNotAdmitted(reads.errors[child.id]!)).length;
  const statuses = [waiting ? `${zh ? "待处理" : "Awaiting Human"} ${waiting}` : null,
    failed ? `${zh ? "执行或会话失败" : "Execution or session failure"} ${failed}` : null,
    unknown ? `${zh ? "结果未知或未确认" : "Unknown or unconfirmed"} ${unknown}` : null,
    readFailed ? `${zh ? "读取失败" : "Read failure"} ${readFailed}` : null,
    readNotExecuted ? `${zh ? "读取未执行" : "Read not executed"} ${readNotExecuted}` : null].filter(Boolean);
  const title = zh ? "子会话" : "Child conversations";
  return createPortal(<Popover.Root modal={false} open={open && visibleActive} onOpenChange={value => { if (visibleActive) setOpen(value); }}>
    <Popover.Trigger className="subagent-sessions-trigger" hidden={!visibleActive}>
      <ConversationIcon size={16} aria-hidden="true" /><span>{title} · {children.length}</span>
      {statuses.length > 0 && <small className="subagent-sessions-trigger__attention">{statuses.join(" · ")}</small>}
    </Popover.Trigger>
    <Popover.Portal {...popup} keepMounted hidden={!visibleActive}>
      <Popover.Positioner side="bottom" align="end" sideOffset={8} collisionPadding={8} className="subagent-sessions-positioner">
        <Popover.Popup ref={panel} className="subagent-sessions-popover" aria-label={title}
          initialFocus={() => readingFocus.current?.isConnected ? readingFocus.current : true} finalFocus={visibleActive}
          onFocusCapture={event => { if (event.target instanceof HTMLElement) readingFocus.current = event.target; }}
          onScroll={event => { if (open && visibleActive) scrollTop.current = event.currentTarget.scrollTop; }}>
          <header><Popover.Title>{title} · {children.length}</Popover.Title><ActionButton purpose="assist" onClick={() => setOpen(false)}>{zh ? "关闭" : "Close"}</ActionButton></header>
          <p className="subagent-sessions-popover__hint">{zh ? "任务名称打开详情；普通委派只读。展开查看各轮任务与诊断。" : "Task names open details. Delegated conversations are read-only. Expand for task rounds and diagnostics."}</p>
          <div className="subagent-sessions-popover__list">
            {visible.map(child => {
              const expandedProps = { expanded: expanded[child.id] === true, onExpandedChange: (value: boolean) => setExpanded(current => ({ ...current, [child.id]: value })) };
              return <SubagentTaskEntries key={child.id} parentSessionId={session.id} child={child}
                  tasks={tasks.filter(task => task.sessionId === child.id)} reads={reads} locale={locale}
                  permissionAttention={attention} unboundStopRequested={stopRequests.some(request => request.sessionId === child.id && request.turnId === null)} {...expandedProps} onOpen={() => props.onOpenSubagent(child)} />;
            })}
          </div>
          {children.length > visibleCount && <ActionButton purpose="assist" onClick={() => setVisibleCount(count => count + 10)}>{zh ? "再显示十个子会话" : "Show ten more conversations"}</ActionButton>}
        </Popover.Popup>
      </Popover.Positioner>
    </Popover.Portal>
  </Popover.Root>, retainedHost.current);
}
