import { DisclosureSummary } from "../../components/ui/Disclosure";
import "./assistantPlanActivity.scss";
import { ActivityItem, type AssistantActivityProps } from "./AssistantActivity";
import { activityIsVisible, type ActivityItemData, type PlanWindowData } from "./activityParts";
import { useState } from "react";

export function AssistantPlanActivity({ args, copy, planLabel, disclosure, sessionId }: AssistantActivityProps & { planLabel: string }) {
  const [expanded, setExpanded] = useState(false);
  const [expandedItems, setExpandedItems] = useState<Record<string, boolean>>({});
  const { plan, items = [] } = args as unknown as { plan: PlanWindowData; items: ActivityItemData[] };
  const visible = items.filter(activityIsVisible);
  const running = visible.filter(item => item.status === "running");
  const settled = visible.filter(item => item.status !== "running");
  const groupOpen = disclosure?.groupOpen() ?? expanded;
  const renderItem = (item: ActivityItemData) => <ActivityItem key={item.id} item={item} copy={copy} sessionId={sessionId}
    expanded={disclosure?.itemOpen(item.id) ?? expandedItems[item.id] ?? false}
    onExpandedChange={open => {
      disclosure?.setItemOpen(item.id, open);
      if (open) disclosure?.setGroupOpen(true);
      setExpandedItems(previous => ({ ...previous, [item.id]: open }));
      if (open) setExpanded(true);
    }} />;
  return <section className="assistant-plan-activity" aria-label={planLabel}>
    <strong>{planLabel}</strong>
    <ul>
      {plan.entries.map((entry, index) => <li key={index}>
        <span aria-hidden="true">{entry.status === "completed" ? "☑" : entry.status === "in_progress" ? "◒" : "☐"} </span>
        {entry.status === "in_progress" ? <strong>{entry.content}</strong> : entry.content}
      </li>)}
    </ul>
    {running.map(renderItem)}
    {settled.length > 0 && <details className="assistant-activity" open={groupOpen} onToggle={event => {
      if (event.target !== event.currentTarget) return;
      disclosure?.setGroupOpen(event.currentTarget.open);
      setExpanded(event.currentTarget.open);
    }}>
      <DisclosureSummary reveal="hover">{copy.agentActivityToolActivity} · {settled.length}</DisclosureSummary>
      {groupOpen && <div className="assistant-activity__content">{settled.map(renderItem)}</div>}
    </details>}
  </section>;
}
