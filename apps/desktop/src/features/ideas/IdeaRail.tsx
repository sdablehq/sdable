import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { ChevronRightIcon } from "../../components/ui/icons";
import "./ideaRail.scss";

type Props = { active: boolean; zh: boolean; children: ReactNode };
const leaf = ".idea-leaf > button:not(.idea-inspect)";

function Preview({
  anchor,
  leave,
  hold,
  zh,
}: {
  zh: boolean;
  anchor: HTMLElement;
  leave: () => void;
  hold: () => void;
}) {
  const tip = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = tip.current;
    if (!el) return;
    const bounds = anchor.getBoundingClientRect();
    const edge = anchor.closest("aside")?.getBoundingClientRect().left ?? bounds.left;
    const left = edge - el.offsetWidth - 6;
    el.style.left = Math.max(6, left) + "px";
    const top =
      left >= 6
        ? bounds.top + (bounds.height - el.offsetHeight) / 2
        : bounds.bottom + el.offsetHeight + 10 < window.innerHeight
          ? bounds.bottom + 4
          : bounds.top - el.offsetHeight - 4;
    el.style.top = Math.max(6, Math.min(window.innerHeight - el.offsetHeight - 6, top)) + "px";
  }, [anchor]);
  return createPortal(
    <div ref={tip} className="idea-peek" role="tooltip" onPointerEnter={hold} onPointerLeave={leave}>
      <button
        type="button"
        aria-label={zh ? "查看想法" : "View idea"}
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => {
          const inspect = anchor.parentElement?.querySelector<HTMLButtonElement>(".idea-inspect");
          (inspect ?? anchor).click();
        }}
      >
        {anchor.querySelector("span")?.textContent}
      </button>
    </div>,
    document.body,
  );
}

export function IdeaRail({ active, zh, children }: Props) {
  const root = useRef<HTMLDivElement>(null);
  const toggle = useRef<HTMLButtonElement>(null);
  const keyboardRow = useRef<HTMLElement | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const [expanded, setExpanded] = useState(false);
  const [preview, setPreview] = useState<HTMLElement | null>(null);
  const cancel = () => window.clearTimeout(timer.current);
  const hide = () => {
    cancel();
    keyboardRow.current = null;
    setPreview(null);
  };
  const leave = () => {
    cancel();
    timer.current = window.setTimeout(hide, 160);
  };
  useEffect(() => {
    if (!active) {
      hide();
      setExpanded(false);
    }
    return cancel;
  }, [active]);
  useEffect(() => {
    if (!active || (!expanded && !preview)) return;
    const dismiss = (event: Event) => {
      const target = event.target;
      if (!(target instanceof Element) || target.closest(".idea-peek,dialog") || root.current?.contains(target)) return;
      hide();
      setExpanded(false);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.target instanceof Element && event.target.closest(".idea-search")) return;
      if (event.key !== "Escape" || event.isComposing || document.querySelector("dialog:modal")) return;
      event.preventDefault();
      if (preview) hide();
      else {
        setExpanded(false);
        if (root.current?.contains(document.activeElement)) toggle.current?.focus({ preventScroll: true });
      }
    };
    document.addEventListener("keydown", escape, true);
    document.addEventListener("pointerdown", dismiss, true);
    document.addEventListener("focusin", dismiss, true);
    window.addEventListener("resize", hide);
    return () => {
      document.removeEventListener("keydown", escape, true);
      document.removeEventListener("pointerdown", dismiss, true);
      document.removeEventListener("focusin", dismiss, true);
      window.removeEventListener("resize", hide);
    };
  }, [active, expanded, preview]);
  useLayoutEffect(() => {
    if (preview && !preview.getClientRects().length) hide();
  });
  const label = expanded ? (zh ? "收起想法" : "Collapse ideas") : zh ? "展开想法" : "Expand ideas";
  return (
    <div
      className="idea-side"
      ref={root}
      data-expanded={expanded && active}
      onScrollCapture={(event) => {
        if (!root.current?.contains(event.target as Node)) return;
        const row = keyboardRow.current;
        if (row && event.target instanceof HTMLElement) {
          const box = event.target.getBoundingClientRect();
          const item = row.getBoundingClientRect();
          if (item.top >= box.top && item.bottom <= box.bottom) return;
        }
        hide();
      }}
      onBlurCapture={(event) => {
        if (event.target === keyboardRow.current) hide();
      }}
      onClickCapture={(event) => {
        if (event.target instanceof Element && !event.target.closest(".idea-peek")) hide();
      }}
      onPointerOver={(event) => {
        if (event.buttons || event.pointerType === "touch" || !(event.target instanceof Element)) return;
        const row = event.target.closest<HTMLElement>(leaf);
        if (!row || (event.relatedTarget instanceof Node && row.contains(event.relatedTarget))) return;
        if (keyboardRow.current) return;
        cancel();
        timer.current = window.setTimeout(
          () => {
            const label = row.querySelector("span");
            setPreview(label && label.clientWidth && label.scrollWidth > label.clientWidth ? row : null);
          },
          preview ? 90 : 360,
        );
      }}
      onPointerOut={(event) => {
        if (!(event.target instanceof Element)) return;
        const row = event.target.closest(leaf);
        if (!keyboardRow.current && row && !(event.relatedTarget instanceof Node && row.contains(event.relatedTarget)))
          leave();
      }}
      onKeyDown={(event) => {
        const row = event.target instanceof Element ? event.target.closest<HTMLElement>(leaf) : null;
        if (!row) return;
        if (event.key === " ") {
          event.preventDefault();
          cancel();
          if (!event.repeat) {
            keyboardRow.current = row === preview ? null : row;
            setPreview(keyboardRow.current);
          }
        } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
          event.preventDefault();
          const rows = Array.from(root.current!.querySelectorAll<HTMLElement>(leaf));
          const next = rows[rows.indexOf(row) + (event.key === "ArrowDown" ? 1 : -1)];
          if (next) {
            keyboardRow.current = next;
            next.focus({ preventScroll: true });
            next.scrollIntoView({ block: "nearest" });
            cancel();
            setPreview(next);
          }
        } else if (event.key === "Tab") hide();
      }}
    >
      {children}
      {active && (
        <button
          type="button"
          ref={toggle}
          className="idea-expand"
          aria-label={label}
          title={label}
          aria-expanded={expanded}
          onClick={() => setExpanded(!expanded)}
        >
          <ChevronRightIcon size={13} aria-hidden="true" />
          <ChevronRightIcon size={13} aria-hidden="true" />
        </button>
      )}
      {active && preview && <Preview zh={zh} anchor={preview} hold={cancel} leave={leave} />}
    </div>
  );
}
