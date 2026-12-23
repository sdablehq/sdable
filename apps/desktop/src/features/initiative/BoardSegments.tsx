import { useEffect, useMemo, useState, type ReactNode } from "react";
import { TooltipIcon } from "../../components/ui/TooltipIcon";
import type { Locale } from "../../i18n/locales";
import type { BoardCard } from "../../types/projection";
import { formatChangeTime } from "../projects/changeTemporalFacts";

type Segment = { id: string };

export function useInitiativeHighlight() {
  const [hovered, hover] = useState<Segment | null>(null);
  const [focused, focus] = useState<Segment | null>(null);
  const [latest, prefer] = useState<"pointer" | "focus">("pointer");
  const byPointer = hovered !== null && (latest === "pointer" || focused === null);
  return { current: byPointer ? hovered : focused, byPointer, hover, focus, prefer };
}

export type InitiativeHighlight = ReturnType<typeof useInitiativeHighlight>;

type SegmentProps = {
  renderCard: (card: BoardCard) => ReactNode;
  locale: Locale;
  highlight: InitiativeHighlight;
  onOpen: (id: string) => void;
  canInclude: boolean;
  onInclude: (id: string) => void;
};

function InitiativeSegment({ initiative, children, locale, highlight, onOpen, canInclude, onInclude }: Omit<SegmentProps, "renderCard"> & {
  initiative: NonNullable<BoardCard["initiative"]>;
  children: ReactNode;
}) {
  const { initiativeId: id, number, title } = initiative;
  const { current, byPointer, hover, focus, prefer } = highlight;
  const target = useMemo(() => ({ id }), [id]);
  const [over, setOver] = useState(false);
  useEffect(() => () => {
    hover(previous => previous === target ? null : previous);
    focus(previous => previous === target ? null : previous);
  }, [target, hover, focus]);
  useEffect(() => { if (!canInclude) setOver(false); }, [canInclude]);
  return <div className="board-initiative-card" data-initiative={id}
    data-linked={current?.id === id || undefined}
    data-current={current === target ? (byPointer ? "pointer" : "focus") : undefined}
    data-drop-target={over || undefined}
    onMouseEnter={() => { hover(target); prefer("pointer"); }}
    onMouseMove={() => { if (!byPointer) prefer("pointer"); }}
    onMouseLeave={() => hover(null)}
    onFocus={() => { focus(target); prefer("focus"); }}
    onBlur={event => { if (!event.currentTarget.contains(event.relatedTarget)) focus(null); }}
    onDragOver={canInclude ? event => {
      event.preventDefault();
      event.dataTransfer.dropEffect = "move";
      setOver(true);
    } : undefined}
    onDragLeave={canInclude ? event => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(false); } : undefined}
    onDrop={canInclude ? event => {
      event.preventDefault();
      setOver(false);
      onInclude(id);
    } : undefined}>
    <TooltipIcon label={title} align="start" trigger={
      <button type="button" className="board-initiative-card__open"
        aria-label={`${locale === "zh-CN" ? "查看专项" : "View initiative"} #${number} · ${title}`}
        onClick={() => onOpen(id)}>#{number}</button>
    } />
    {children}
  </div>;
}

function visibleSegments(pages: BoardCard[][]) {
  type Group = { heading: string | null; cards: [BoardCard, ...BoardCard[]] };
  const groups: Group[] = [];
  let previousDay: string | null = null;
  for (const page of pages) {
    let group: Group | undefined;
    for (const card of page) {
      const { change, initiative } = card;
      const day = change.stage === "Done" ? formatChangeTime(change.stageEnteredAtMs, "detail").text.slice(0, 10) : null;
      if (group && initiative && group.cards[0].initiative?.initiativeId === initiative.initiativeId && day === previousDay) {
        group.cards.push(card);
      } else {
        group = { heading: day !== previousDay ? day : null, cards: [card] };
        groups.push(group);
      }
      previousDay = day;
    }
  }
  return groups;
}

function useCalendarDay(enabled: boolean) {
  const [day, setDay] = useState(() => new Date());
  useEffect(() => {
    if (!enabled) return;
    let timer: number;
    const tick = () => {
      const now = new Date();
      setDay(now);
      const midnight = new Date(now).setHours(24, 0, 0, 0);
      timer = window.setTimeout(tick, midnight - now.getTime());
    };
    tick();
    return () => window.clearTimeout(timer);
  }, [enabled]);
  return day;
}

export function BoardSegments({ pages, renderCard, ...props }: SegmentProps & { pages: BoardCard[][] }) {
  const segments = visibleSegments(pages);
  const now = useCalendarDay(segments.some(segment => !!segment.heading));
  const today = formatChangeTime(now.getTime(), "detail").text.slice(0, 10);
  const yesterday = formatChangeTime(new Date(now).setDate(now.getDate() - 1), "detail").text.slice(0, 10);
  const zh = props.locale === "zh-CN";
  const dayLabel = (day: string) => day === today ? (zh ? "今天" : "Today")
    : day === yesterday ? (zh ? "昨天" : "Yesterday") : day;
  return segments.flatMap(({ heading, cards }) => {
    const { change, initiative } = cards[0];
    return [
      heading && <h3 className="board-done-day" key={`day-${change.id}`}><time dateTime={heading}>{dayLabel(heading)}</time></h3>,
      initiative ? <InitiativeSegment key={change.id} initiative={initiative} {...props}>
        {cards.map(renderCard)}
      </InitiativeSegment> : renderCard(cards[0]),
    ];
  });
}
