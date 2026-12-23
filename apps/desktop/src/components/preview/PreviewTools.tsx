import { useEffect, useRef, useState, type ReactNode } from "react";
import { useFloatingPosition } from "../ui/useFloatingPosition";
import { ChevronDownIcon, DragPaneIcon, MoreHorizontalIcon, SwapSideIcon } from "../ui/icons";
import "./previewTools.scss";

type Props = {
  zh: boolean;
  left: boolean;
  setLeft: (left: boolean) => void;
  multiple: boolean;
  zoom: ReactNode;
  children: ReactNode;
  more: ReactNode;
};

export function PreviewTools({ zh, left, setLeft, multiple, zoom, children, more }: Props) {
  const [closed, collapse] = useState(false);
  const [expanded, expand] = useState(false);
  const floating = useFloatingPosition<HTMLDivElement>({ onSide: setLeft });
  const { position, limits } = floating;
  const nearLeft = position ? position.left < limits.x / 2 : left;
  const room = position ? (nearLeft ? limits.x - position.left : position.left) : limits.x - 14;
  const menu = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const grip = closed ? (zh ? "展开工具栏" : "Expand tools") : zh ? "收起工具栏" : "Collapse tools";
  const label = zh ? "更多操作" : "More actions";
  useEffect(() => {
    if (!expanded) return;
    const dismiss = (e: Event) => {
      if (!menu.current?.contains(e.target as Node)) expand(false);
    };
    const blur = () => expand(false);
    const escape = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      expand(false);
      trigger.current?.focus();
    };
    document.addEventListener("pointerdown", dismiss, true);
    document.addEventListener("focusin", dismiss);
    window.addEventListener("blur", blur);
    document.addEventListener("keydown", escape, true);
    return () => {
      document.removeEventListener("pointerdown", dismiss, true);
      document.removeEventListener("focusin", dismiss);
      window.removeEventListener("blur", blur);
      document.removeEventListener("keydown", escape, true);
    };
  }, [expanded]);
  return (
    <div
      className="preview-tools"
      role="group"
      aria-label={zh ? "预览工具" : "Preview tools"}
      ref={floating.ref}
      style={floating.style}
      data-left={nearLeft}
      data-multiple={multiple}
    >
      <div className="preview-tools__rail" {...floating.handle}>
        <button
          type="button"
          className="preview-tools__grip"
          aria-label={grip}
          aria-expanded={!closed}
          title={grip + (zh ? " · 拖动或用方向键移动" : " · Drag or use the arrow keys to move")}
          onKeyDown={floating.key}
          onClick={() => collapse(!closed)}
        >
          {closed ? <ChevronDownIcon /> : <DragPaneIcon />}
        </button>
        {zoom}
        <div className="preview-tools__items" hidden={closed}>
          {children}
          <div ref={menu}>
            <button
              type="button"
              title={label}
              aria-label={label}
              aria-expanded={expanded}
              ref={trigger}
              onClick={() => expand(!expanded)}
            >
              <MoreHorizontalIcon />
            </button>
            {expanded && (
              <div
                className="preview-tools__menu"
                onPointerDown={(e) => e.stopPropagation()}
                style={{ width: Math.max(120, Math.min(212, room - 16)) }}
                onClick={(e) => {
                  if ((e.target as HTMLElement).closest("button")) expand(false);
                }}
                onChange={() => expand(false)}
              >
                {more}
                <button
                  type="button"
                  onClick={() => {
                    floating.reset();
                    setLeft(!nearLeft);
                  }}
                >
                  <SwapSideIcon />
                  {zh ? "工具栏换边" : "Switch toolbar side"}
                </button>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
