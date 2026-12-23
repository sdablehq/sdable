import { useLayoutEffect, useRef, useState } from "react";
import { MaximizeIcon, MinimizeIcon } from "./icons";
import "./workViewport.scss";

// Promote the same dialog into the top layer. Moving its iframe into a portal reloads the document.
export function useWorkViewport(available: boolean) {
  const ref = useRef<HTMLDialogElement>(null);
  const [active, setActive] = useState(false);
  const expanded = active && available;
  useLayoutEffect(() => {
    const node = ref.current;
    if (!available) setActive(false);
    if (!node || node.matches(":modal") === expanded) return;
    node.close();
    if (expanded) node.showModal();
    else node.show();
    node.querySelector<HTMLButtonElement>(".work-zoom")?.focus({ preventScroll: true });
  }, [expanded, available]);
  return {
    dialog: {
      ref,
      open: true,
      onCancel: (e: React.SyntheticEvent<HTMLDialogElement>) => {
        e.preventDefault();
        setActive(false);
      },
    },
    expanded,
    toggle: () => setActive(!expanded),
  };
}

export function WorkZoom({ zh, expanded, toggle }: { zh: boolean; expanded: boolean; toggle: () => void }) {
  const label = expanded ? (zh ? "退出沉浸" : "Exit immersive view") : zh ? "沉浸模式" : "Immersive view";
  return (
    <button
      type="button"
      className="work-zoom"
      onClick={toggle}
      title={label + (expanded ? " (Esc)" : "")}
      aria-label={label}
      aria-pressed={expanded}
    >
      {expanded ? <MinimizeIcon /> : <MaximizeIcon />}
      <span>{label}</span>
    </button>
  );
}
