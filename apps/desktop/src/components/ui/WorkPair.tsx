import { ConfigProvider, Splitter } from "antd";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { CloseIcon, DockPaneIcon, DragPaneIcon, FloatPaneIcon, SwapSideIcon, WidenPaneIcon } from "./icons";
import { PopupContainer } from "./PopupContainer";
import { useFloatingPosition } from "./useFloatingPosition";
import "./workPair.scss";

type Props = {
  zh: boolean;
  children: ReactNode;
  companion: ReactNode;
  title: string;
  open: boolean;
  onClose: () => void;
  annotation?: { content: ReactNode; title: string; close: () => void; left: boolean };
  tools?: ReactNode;
  toolsLeft?: boolean;
  onBeforeDock?: () => void;
  onDockedChange?: (docked: boolean) => void;
};
const clamp = (value: number, min: number, max: number) => Math.min(Math.max(min, value), Math.max(min, max));

// Keep both roots at the same DOM addresses. Moving a web frame, even via a
// React portal, reloads it. Only the split direction and panel geometry change.
export function WorkPair({
  zh,
  children,
  companion,
  title: chatTitle,
  open: chatOpen,
  onClose: closeChat,
  annotation,
  tools,
  toolsLeft,
  onBeforeDock,
  onDockedChange,
}: Props) {
  const title = annotation?.title ?? chatTitle;
  const open = !!annotation || chatOpen;
  const onClose = annotation?.close ?? closeChat;
  const host = useRef<HTMLDivElement>(null);
  const [size, measure] = useState({ width: 0, height: 0 });
  const [placements, place] = useState<
    Record<
      "notes" | "chat",
      {
        left?: boolean;
        floating: boolean;
      }
    >
  >({ notes: { floating: true }, chat: { floating: true } });
  const slot = annotation ? "notes" : "chat";
  const { left = annotation?.left ?? false, floating } = placements[slot];
  const update = (changes: Partial<(typeof placements)["chat"]>) =>
    place((current) => ({ ...current, [slot]: { ...current[slot], ...changes } }));
  const [width, resize] = useState(390);
  const [height, stretch] = useState(330);
  const [wide, widen] = useState(false);
  useLayoutEffect(() => {
    const node = host.current!;
    function read() {
      const { clientWidth: width, clientHeight: height } = node;
      if (width && height)
        measure((prev) => (prev.width === width && prev.height === height ? prev : { width, height }));
    }
    read();
    const observer = new ResizeObserver(read);
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  const vertical = size.width < 760;
  const overlay = floating || (vertical && size.height < 560);
  const docked = open && !overlay;
  useLayoutEffect(() => onDockedChange?.(docked), [docked, onDockedChange]);
  const length = vertical ? size.height : size.width;
  const min = vertical ? 245 : 316;
  const max = Math.max(min, length - (vertical ? 200 : 350));
  const extent = docked ? clamp(wide ? length * 0.58 : vertical ? height : width, min, max) : 0;
  // Splitter may measure the previous axis during a horizontal/vertical
  // transition. Resolve the remainder against the live container instead of
  // remounting Splitter (which would reload every web preview).
  const remaining = "calc(100% - " + extent + "px)";
  const bounds = vertical
    ? { minHeight: remaining, maxHeight: remaining }
    : { minWidth: remaining, maxWidth: remaining };
  const gutter = tools ? 66 : 8;
  const floatingWidth = Math.min(annotation ? 350 : 404, Math.max(0, size.width - gutter - 12));
  const floatingHeight = Math.min(532, Math.max(0, size.height - 24));
  const panel = useFloatingPosition<HTMLElement>({
    enabled: open && overlay,
    slot,
    onSide: (side) => {
      if (side !== left) update({ left: side });
    },
  });
  const inset = left === toolsLeft && tools ? gutter : 12;
  const start = left ? inset : Math.max(8, size.width - floatingWidth - inset);
  const swap = zh ? (annotation ? "批注换边" : "对话换边") : "Switch sides";
  const changeSize = wide ? (zh ? "还原宽度" : "Restore size") : zh ? "加宽对话" : "Widen conversation";
  const mode = overlay ? (zh ? "停靠" : "Dock") : zh ? "悬浮" : "Float";
  const close = annotation ? (zh ? "收起批注" : "Hide annotations") : zh ? "收起对话" : "Hide conversation";
  const reverse = left && !vertical && docked;
  return (
    <div ref={host} className="work-pair" data-docked={docked} data-float={overlay} data-left={reverse}>
      <ConfigProvider direction={reverse ? "rtl" : "ltr"}>
        <Splitter
          orientation={vertical ? "vertical" : "horizontal"}
          destroyOnHidden={false}
          onResize={(sizes) => {
            if (!docked || !Number.isFinite(sizes[1])) return;
            widen(false);
            (vertical ? stretch : resize)(sizes[1]!);
          }}
        >
          <Splitter.Panel className="work-pair__main" style={bounds} resizable={docked}>
            <ConfigProvider direction="ltr">
              {children}
              {tools}
            </ConfigProvider>
          </Splitter.Panel>
          <Splitter.Panel
            className="work-pair__secondary"
            style={vertical ? { minHeight: extent, maxHeight: extent } : { minWidth: extent, maxWidth: extent }}
            size={extent}
            min={docked ? min : 0}
            max={max}
            resizable={docked}
          >
            <ConfigProvider direction="ltr">
              <aside
                ref={panel.ref}
                className="work-pair__panel"
                data-panel={slot}
                hidden={!open}
                inert={!open}
                aria-label={title}
                style={
                  overlay
                    ? {
                        left: start,
                        top: 12,
                        ...panel.style,
                        width: floatingWidth,
                        height: annotation ? "fit-content" : floatingHeight,
                      }
                    : undefined
                }
              >
                <div className="work-pair__bar">
                  <div className="work-pair__handle" {...panel.handle}>
                    {overlay && <DragPaneIcon aria-hidden="true" />}
                    <strong title={title}>{title}</strong>
                  </div>
                  {(!vertical || overlay) && (
                    <button
                      type="button"
                      title={swap}
                      aria-label={swap}
                      onClick={() => {
                        panel.reset();
                        update({ left: !left });
                      }}
                    >
                      <SwapSideIcon aria-hidden="true" />
                    </button>
                  )}
                  {!vertical && !overlay && !annotation && (
                    <button
                      type="button"
                      aria-pressed={wide}
                      title={changeSize}
                      aria-label={changeSize}
                      onClick={() => widen(!wide)}
                    >
                      <WidenPaneIcon aria-hidden="true" />
                    </button>
                  )}
                  {(!vertical || size.height >= 560) && (
                    <button
                      type="button"
                      title={mode}
                      onClick={() => {
                        if (floating) onBeforeDock?.();
                        update({ floating: !floating });
                      }}
                    >
                      {overlay ? <DockPaneIcon aria-hidden="true" /> : <FloatPaneIcon aria-hidden="true" />}
                      {mode}
                    </button>
                  )}
                  <button type="button" title={close} aria-label={close} onClick={onClose}>
                    <CloseIcon aria-hidden="true" />
                  </button>
                </div>
                <div className="work-pair__content" hidden={!!annotation}>
                  <PopupContainer.Provider value={host}>{companion}</PopupContainer.Provider>
                </div>
                {annotation?.content}
              </aside>
            </ConfigProvider>
          </Splitter.Panel>
        </Splitter>
      </ConfigProvider>
    </div>
  );
}
