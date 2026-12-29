import { useRef, useState } from "react";
import {
  AddIcon,
  ConnectedIcon,
  SearchIcon,
  CloseIcon,
  GuideIcon,
  TextBulletListIcon,
  PeopleIcon,
  ArrowSortDownLinesIcon,
  ArrowSortUpLinesIcon,
} from "../../components/ui/icons";

const modes = [
  ["linked", GuideIcon, "关联", "Linked"],
  ["flat", TextBulletListIcon, "平铺", "Flat"],
  ["source", PeopleIcon, "来源", "Source"],
] as const;
export type Mode = (typeof modes)[number][0];

type Props = {
  zh: boolean;
  mode: Mode;
  switchTo: (mode: Mode) => void;
  text: string;
  search: (text: string) => void;
  capture: () => void;
  expanded: boolean;
  adjust: (() => void) | undefined;
  toggleAll?: (() => void) | undefined;
};

export function IdeaToolbar({ zh, mode, switchTo, text, search, capture, expanded, toggleAll, adjust }: Props) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const find = zh ? "搜索想法与方向" : "Find ideas and topics";
  const close = zh ? "关闭搜索" : "Close search";
  const adjustLabel = zh ? "调整关联" : "Adjust connections";
  const fold = expanded ? (zh ? "全部收起" : "Collapse all") : zh ? "全部展开" : "Expand all";
  const FoldIcon = expanded ? ArrowSortUpLinesIcon : ArrowSortDownLinesIcon;
  const dismiss = () => {
    search("");
    setOpen(false);
    requestAnimationFrame(() => trigger.current?.focus());
  };
  return (
    <div className="idea-toolbar">
      <div hidden={open} className="idea-actions">
        <button type="button" ref={trigger} title={find} aria-label={find} onClick={() => setOpen(true)}>
          <SearchIcon size={15} />
        </button>
        {modes.map(([id, Icon, cn, en]) => (
          <button
            key={id}
            type="button"
            title={zh ? cn : en}
            aria-label={zh ? cn : en}
            aria-pressed={mode === id}
            onClick={() => switchTo(id)}
          >
            <Icon size={15} />
          </button>
        ))}
        {mode === "flat" && (
          <button type="button" title={adjustLabel} aria-label={adjustLabel} disabled={!adjust} onClick={adjust}>
            <ConnectedIcon size={15} />
          </button>
        )}
        {toggleAll && (
          <button type="button" title={fold} aria-label={fold} onClick={toggleAll}>
            <FoldIcon size={15} />
          </button>
        )}
        <CaptureButton zh={zh} capture={capture} />
      </div>
      {open && (
        <div
          className="idea-search"
          onBlur={(event) => {
            if (!text && !event.currentTarget.contains(event.relatedTarget)) setOpen(false);
          }}
          onKeyDown={(event) => {
            if (event.key === "Escape" && !event.nativeEvent.isComposing) {
              event.preventDefault();
              event.stopPropagation();
              dismiss();
            }
          }}
        >
          <SearchIcon size={15} aria-hidden="true" />
          <input
            autoFocus
            type="search"
            value={text}
            placeholder={zh ? "搜索" : "Search"}
            aria-label={find}
            onChange={(e) => search(e.target.value)}
          />
          <button type="button" aria-label={close} title={close} onClick={dismiss}>
            <CloseIcon size={14} />
          </button>
        </div>
      )}
    </div>
  );
}

export function CaptureButton({ zh, capture }: Pick<Props, "zh" | "capture">) {
  const add = zh ? "从原文记下" : "Capture";
  return (
    <button className="idea-add" type="button" title={add} aria-label={add} onClick={capture}>
      <AddIcon size={16} aria-hidden="true" />
    </button>
  );
}
