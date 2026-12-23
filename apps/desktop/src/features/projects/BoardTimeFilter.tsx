import { useState } from "react";
import { reportError } from "../../lib/errorReporting";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import type { Translation } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { FilterIcon } from "../../components/ui/icons";
import { DateTimePicker } from "./DateTimePicker";
import { boardTimePreset, boardTimeRange, isRelativeBoardTime, type BoardTimeSelection } from "./boardTimeRange";
import { useUnsavedDraft, useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";

export function useBoardTimeFilter(projectId: string) {
  const workspace = useWorkspaceOwner();
  const selection = useWorkspaceValue(projectId, state => state.board.time);
  const setSelection = (value: BoardTimeSelection) => workspace.filterBoardTime(projectId, value);
  return { selection, setSelection };
}

export function BoardTimeFilter({ selection, onChange, t, projectId }: {
  selection: BoardTimeSelection; onChange: (selection: BoardTimeSelection) => void;
  t: Translation; projectId?: string | undefined;
}) {
  const popup = usePopupContainer();
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState(selection);
  useUnsavedDraft(projectId, "board-time-filter-draft", open && (draft.start !== selection.start || draft.end !== selection.end));
  const [error, setError] = useState(false);
  const options = [["today", t.today], ["7", t.last7Days], ["30", t.last30Days]] as const;
  const timeLabel = (value: string) => ({
    now: t.timeNow, "now/d": t.timeTodayStart, "now-7d": t.time7DaysAgo, "now-30d": t.time30DaysAgo,
  }[value] ?? value.replace("T", " ").slice(0, 16));
  const preset = options.find(([id]) => {
    const range = boardTimePreset(id);
    return draft.start === range.start && draft.end === range.end;
  })?.[0];
  const summary = `${timeLabel(selection.start)} – ${timeLabel(selection.end)}`;
  const triggerLabel = `${t.boardFilter}: ${summary}`;
  return <div className="board-time-filter">
    <Popover.Root open={open} onOpenChange={next => { setOpen(next); if (next) { setDraft(selection); setError(false); } }}>
      <Popover.Trigger className="board-time-filter__trigger" aria-label={triggerLabel} title={triggerLabel}><FilterIcon size={16} aria-hidden="true" /></Popover.Trigger>
      <Popover.Portal {...popup}><Popover.Positioner align="end" sideOffset={6} className="board-filter-positioner"><Popover.Popup className="board-time-filter__menu" aria-label={t.boardFilter}>
        <form onSubmit={event => { event.preventDefault(); try { boardTimeRange(draft); onChange(draft); setError(false); setOpen(false); } catch (failure) { setError(true); reportError(failure, { title: t.invalidDateRange }); } }}>
          <div className="board-time-filter__applied"><span>{t.timeFilter}</span><strong>{summary}</strong></div>
          <div className="board-time-filter__presets">{options.map(([id, text]) => <button type="button" aria-pressed={preset === id} key={id} onClick={() => { setDraft(boardTimePreset(id)); setError(false); }}>{text}</button>)}</div>
          <div className="board-time-filter__dates">
            <DateTimePicker label={t.rangeStart} value={draft.start} relativeLabel={isRelativeBoardTime(draft.start) ? timeLabel(draft.start) : undefined} chinese={t.today === "今天"} onChange={start => setDraft({ ...draft, start })} />
            <span aria-hidden="true">–</span>
            <DateTimePicker label={t.rangeEnd} value={draft.end} relativeLabel={isRelativeBoardTime(draft.end) ? timeLabel(draft.end) : undefined} nowLabel={t.timeNow} chinese={t.today === "今天"} onChange={end => setDraft({ ...draft, end })} />
          </div>
          {error && <small role="alert">{t.invalidDateRange}</small>}
          <div className="board-time-filter__footer"><ActionButton purpose="assist" type="submit">{t.applyRange}</ActionButton></div>
        </form>
      </Popover.Popup></Popover.Positioner></Popover.Portal>
    </Popover.Root>
  </div>;
}
