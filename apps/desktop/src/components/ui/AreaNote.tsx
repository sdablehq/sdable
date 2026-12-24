import { useLayoutEffect, useRef, useState, type PointerEvent } from "react";
import { FloatingGrip } from "./FloatingGrip";
import { useFloatingPosition } from "./useFloatingPosition";
import "./areaNote.scss";

type Viewport = { width: number; height: number };
type Corner = { x: number; y: number };
type SelectionArea = Corner & Viewport;
type Box = { a: Corner; b: Corner; screen: Viewport; fit: number; left: number; top: number };
type Props = {
  zh: boolean;
  draft?: string | undefined;
  onDraft?: ((text: string) => void) | undefined;
  viewport?: Viewport | undefined;
  shrinkOnly?: boolean;
  submitLabel: string;
  onSelect?: ((area: SelectionArea) => void) | undefined;
  submit: (scene: string, note: string, center: Corner, screen: Viewport) => Promise<void | string> | void;
  failureLabel?: string;
  cancel: () => void;
};

function corner(event: PointerEvent, box: Omit<Box, "a" | "b">): Corner {
  const rect = event.currentTarget.getBoundingClientRect();
  return {
    x: Math.round(Math.max(0, Math.min(box.screen.width, (event.clientX - rect.left - box.left) / box.fit))),
    y: Math.round(Math.max(0, Math.min(box.screen.height, (event.clientY - rect.top - box.top) / box.fit))),
  };
}

function selection({ a, b }: Pick<Box, "a" | "b">): SelectionArea {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(b.x - a.x),
    height: Math.abs(b.y - a.y),
  };
}

function projection(width: number, height: number, screen: Viewport, shrinkOnly?: boolean) {
  const fit = Math.min(width / screen.width, height / screen.height, shrinkOnly ? 1 : Infinity);
  return { screen, fit, left: (width - screen.width * fit) / 2, top: (height - screen.height * fit) / 2 };
}

export function AreaNote({
  zh,
  viewport,
  shrinkOnly,
  onSelect,
  submitLabel,
  submit,
  cancel,
  failureLabel,
  draft,
  onDraft,
}: Props) {
  const floating = useFloatingPosition<HTMLFormElement>();
  const [box, setBox] = useState<Box>();
  const [comment, setComment] = useState(draft ?? "");
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const [finished, setFinished] = useState(false);
  const sending = useRef(false);
  const pointer = useRef<number | null>(null);
  const editor = useRef<HTMLInputElement>(null);

  const surface = useRef<HTMLDivElement>(null);
  const { width: screenWidth, height: screenHeight } = viewport ?? {};
  useLayoutEffect(() => {
    const node = surface.current;
    if (!node) return;
    function update() {
      if (!node?.clientWidth || !node.clientHeight) return;
      const { clientWidth: w, clientHeight: h } = node;
      const screen = { width: screenWidth ?? w, height: screenHeight ?? h };
      // A split only changes the scale. A real page reflow needs a new
      // selection, but the user's text can still be kept for it.
      setBox((prev) => {
        if (!prev || prev.screen.width !== screen.width || prev.screen.height !== screen.height) return undefined;
        return { ...prev, ...projection(w, h, screen, shrinkOnly) };
      });
    }
    update();
    const resize = new ResizeObserver(update);
    resize.observe(node);
    return () => resize.disconnect();
  }, [screenWidth, screenHeight, shrinkOnly]);
  function start(event: PointerEvent<HTMLDivElement>) {
    if (busy || pointer.current !== null || event.button !== 0) return;
    const { width, height } = event.currentTarget.getBoundingClientRect();
    const screen = viewport ?? { width: Math.round(width), height: Math.round(height) };
    const origin = projection(width, height, screen, shrinkOnly);
    const a = corner(event, origin);
    if (!a.x || !a.y || a.x >= screen.width || a.y >= screen.height) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    pointer.current = event.pointerId;
    setFinished(false);
    setBox({ ...origin, a, b: a });
  }
  function move(event: PointerEvent<HTMLDivElement>) {
    if (!box || event.pointerId !== pointer.current) return;
    setBox({ ...box, b: corner(event, box) });
  }
  const { x, y, width, height } = box ? selection(box) : { x: 0, y: 0, width: 0, height: 0 };
  const scene = box
    ? `${box.screen.width} × ${box.screen.height} · (${x}, ${y})${width && height ? " – (" + (x + width) + ", " + (y + height) + ")" : ""}`
    : "";
  async function send() {
    if (!box || !finished || sending.current || !comment.trim() || !scene) return;
    sending.current = true;
    setBusy(true);
    setFailure("");
    try {
      const reason = await submit(scene, comment.trim(), { x: x + width / 2, y: y + height / 2 }, box.screen);
      if (reason) setFailure(reason);
      else cancel();
    } catch {
      setFailure(failureLabel ?? (zh ? "未能保存，请重试" : "Could not save. Try again."));
    } finally {
      sending.current = false;
      setBusy(false);
    }
  }
  return (
    <div
      className="area-note"
      onKeyDown={(event) => {
        if (event.key === "Escape" && !event.nativeEvent.isComposing) {
          event.preventDefault();
          event.stopPropagation();
          if (!busy) cancel();
        }
      }}
    >
      <div
        ref={surface}
        className="area-note__glass"
        aria-label={zh ? "圈选画面" : "Mark an area"}
        role="group"
        onPointerDown={start}
        onPointerMove={move}
        onPointerCancel={() => {
          pointer.current = null;
          setBox(undefined);
        }}
        onPointerUp={(e) => {
          if (e.pointerId !== pointer.current) return;
          pointer.current = null;
          if (!box) return;
          const finalBox = { ...box, b: corner(e, box) };
          setBox(finalBox);
          onSelect?.(selection(finalBox));
          setFinished(true);
          requestAnimationFrame(() => editor.current?.focus({ preventScroll: true }));
        }}
      >
        {box && (
          <div
            className="area-note__box"
            style={{
              left: box.left + x * box.fit,
              top: box.top + y * box.fit,
              width: Math.max(5, width * box.fit),
              height: Math.max(5, height * box.fit),
            }}
          />
        )}
      </div>
      <form
        ref={floating.ref}
        style={floating.style}
        className="area-note__bar"
        data-top={
          floating.position
            ? floating.position.top < floating.limits.y / 2
            : box && y + height / 2 > box.screen.height / 2
        }
        onSubmit={(e) => {
          e.preventDefault();
          void send();
        }}
      >
        <FloatingGrip zh={zh} floating={floating} />
        {(finished && box) || comment ? (
          <>
            <input
              ref={editor}
              aria-label={zh ? "标记说明" : "Annotation"}
              value={comment}
              onChange={(e) => {
                setComment(e.target.value);
                onDraft?.(e.target.value);
                setFailure("");
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter" && (event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229)) {
                  event.preventDefault();
                }
              }}
              disabled={busy}
              maxLength={3000}
              placeholder={zh ? "这里想怎么改？" : "What would you change here?"}
            />
            {finished && box ? (
              <button type="submit" disabled={busy || !comment.trim()}>
                {submitLabel}
              </button>
            ) : (
              <span>{zh ? "请重新圈选位置" : "Mark the area again"}</span>
            )}
          </>
        ) : (
          <span>{zh ? "拖动画框，或点一下标记位置" : "Drag to outline an area or click a point"}</span>
        )}
        <button type="button" disabled={busy} autoFocus onClick={cancel}>
          {zh ? "取消" : "Cancel"}
        </button>
        {failure && <small role="alert">{failure}</small>}
      </form>
    </div>
  );
}
