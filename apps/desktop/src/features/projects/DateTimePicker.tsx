import { useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { DayPicker } from "@daypicker/react";
import { zhCN, enUS } from "@daypicker/react/locale";
import { ActionButton } from "../../components/ui/ActionButton";
import { boardTimeDate, localDateTime } from "./boardTimeRange";
import "@daypicker/react/style.css";

export function DateTimePicker({ value, onChange, label, chinese, relativeLabel, nowLabel }: {
  value: string; onChange: (value: string) => void; label: string; chinese: boolean;
  relativeLabel?: string | undefined; nowLabel?: string;
}) {
  const popup = usePopupContainer();
  const [open, setOpen] = useState(false);
  const date = boardTimeDate(value);
  return <div className="board-date-picker">
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger aria-label={label} className="board-date-picker__date">{relativeLabel ?? value.slice(0, 10)}</Popover.Trigger>
      <Popover.Portal {...popup}><Popover.Positioner sideOffset={6} className="board-filter-positioner"><Popover.Popup className="board-date-picker__calendar" aria-label={label}>
        {nowLabel && <ActionButton purpose="assist" type="button" onClick={() => { onChange("now"); setOpen(false); }}>{nowLabel}</ActionButton>}
        <DayPicker mode="single" required selected={date} defaultMonth={date} locale={chinese ? zhCN : enUS} disabled={{ before: new Date(1970, 0, 1) }} onSelect={day => { const next = new Date(date); next.setFullYear(day.getFullYear(), day.getMonth(), day.getDate()); onChange(localDateTime(next)); setOpen(false); }} />
      </Popover.Popup></Popover.Positioner></Popover.Portal>
    </Popover.Root>
    {!relativeLabel && <input type="time" step="60" aria-label={`${label} ${chinese ? "时间" : "time"}`} value={value.slice(11, 16)} onChange={event => { if (event.target.value) onChange(`${value.slice(0, 10)}T${event.target.value}`); }} />}
  </div>;
}
