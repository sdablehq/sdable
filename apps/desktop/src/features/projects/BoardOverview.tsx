import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { useMemo, useState } from "react";
import { CheckCircleIcon, ConversationIcon, PlayIcon } from "../../components/ui/icons";
import { useWork } from "../exploration/work";

// Use project-wide activity, independent of the visible columns, their paging and date range.
export function BoardOverview() {
  const work = useWork();
  const popup = usePopupContainer();
  const [selected, select] = useState<string | null>(null);
  const changes = work?.catalog.changes;
  const groups = useMemo(() => {
    if (!changes) return [];
    const zh = work?.zh;
    return [
      { id: "running", label: zh ? "执行中" : "Working", Icon: PlayIcon,
        items: changes.filter(c => c.stage === "Running" && c.running && !c.pending) },
      { id: "pending", label: zh ? "待答复" : "Needs reply", Icon: ConversationIcon,
        items: changes.filter(c => c.stage === "Running" && c.pending) },
      { id: "ready", label: zh ? "待验收" : "Awaiting acceptance", Icon: CheckCircleIcon,
        items: changes.filter(c => c.stage === "Ready") },
    ];
  }, [changes, work?.zh]);

  if (!work) return null;
  const known = !work.loading && !work.error;
  const scope = work.zh ? "整个项目" : "Whole project";
  return <div className="board-overview" role="group" aria-label={scope}>
    {groups.map(({id, label, Icon, items}) => {
      const count = known ? items.length : "—";
      return <Popover.Root key={id} open={known && !!items.length && selected === id}
        onOpenChange={open => select(current => open ? id : current === id ? null : current)}>
        <Popover.Trigger type="button" data-status={id} disabled={!known || !items.length}
          title={scope + " · " + label} aria-label={label + " " + count}>
          <Icon size={16} aria-hidden="true"/><strong>{count}</strong><span>{label}</span>
        </Popover.Trigger>
        <Popover.Portal {...popup}>
          <Popover.Positioner className="board-filter-positioner" align="end" sideOffset={6}>
            <Popover.Popup className="board-overview__list" aria-label={label}>
              <h3>{label}<small>{scope}</small></h3>
              {items.map(item => <button key={item.id} type="button"
                onClick={() => { select(null); work.open("change", item.id); }}>{item.title}</button>)}
            </Popover.Popup>
          </Popover.Positioner>
        </Popover.Portal>
      </Popover.Root>;
    })}
  </div>;
}
