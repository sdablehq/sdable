import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { CloseIcon } from "./icons";
import "./workSurface.scss";

export type WorkItem = {
  id: string;
  label: string;
  body: ReactNode;
  tools?: ReactNode;
  parked?: boolean;
  order?: number;
};

type Props = {
  zh: boolean;
  items: WorkItem[];
  selected: string | undefined;
  activate?: (id: string) => void;
  remove?: (id: string) => void;
};

// Content layout only. The conversation and its split lie outside this grid.
// Stable keys (including parked items) preserve iframe and document state.
export function WorkSurface({ zh, items, selected, activate, remove }: Props) {
  const root = useRef<HTMLDivElement>(null);
  const count = items.filter((item) => !item.parked).length;
  const [columns, setColumns] = useState(1);
  useLayoutEffect(() => {
    const node = root.current!;
    const measure = () => {
      const { clientWidth: width, clientHeight: height } = node;
      if (!width || !height) return;
      const slots = Math.max(1, Math.floor(width / 330));
      const desired = Math.ceil(Math.sqrt((count * width) / (height * 1.45)));
      setColumns(Math.max(1, Math.min(count, slots, Math.max(2, desired))));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, [count]);
  const multiple = count > 1;
  return (
    <div
      ref={root}
      className="work-surface"
      data-many={multiple}
      style={{ gridTemplateColumns: `repeat(${Math.max(1, Math.min(count, columns))}, minmax(0, 1fr))` }}
    >
      {items.map((item) => {
        const active = item.id === selected;
        const pick = () => {
          if (!active && !item.parked) activate?.(item.id);
        };
        const label = (zh ? "移出工作面" : "Remove from view") + " · " + item.label;
        return (
          <div
            key={item.id}
            style={{ order: item.order }}
            className="work-surface__item"
            hidden={item.parked}
            inert={item.parked}
            data-current={active}
          >
            {multiple && (
              <div className="work-surface__tab">
                <button type="button" aria-pressed={active} title={item.label} onClick={pick}>
                  <span>{item.label}</span>
                </button>
                {item.tools}
                {remove && (
                  <button type="button" aria-label={label} title={label} onClick={() => remove(item.id)}>
                    <CloseIcon aria-hidden="true" />
                  </button>
                )}
              </div>
            )}
            <div className="work-surface__body" onFocusCapture={pick} onPointerDownCapture={pick}>
              {item.body}
            </div>
          </div>
        );
      })}
    </div>
  );
}
