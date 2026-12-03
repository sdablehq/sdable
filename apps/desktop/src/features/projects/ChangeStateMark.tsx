import { useId } from "react";
import type { ChangeRuntimeState } from "../../types/projection";
import { AttentionMark } from "../../components/ui/AttentionMark";
import "./ChangeStateMark.scss";

export function ChangeStateMark({ state, label, attentionLabel }: { state: ChangeRuntimeState; label: string; attentionLabel: string }) {
  const id = useId();
  const running = state.stage === "running";
  const moving = running && ["starting", "executing", "continuing"].includes(state.activity.kind);
  const mountain = "M32 220v-28.5L84 130l24.5 28.88V220H32Z M115.5 156.58 166 64l70 127.5V220H115.5Z";
  return <span className={`change-state-mark change-state-mark--${state.stage}${moving ? " change-state-mark--active" : ""}`}>
    <svg viewBox="0 0 256 256" role="img" aria-label={label}>
      <defs><clipPath id={id}><path d={mountain} /></clipPath></defs>
      <path className="change-state-mark__outline" d={mountain} />
      {running && <g clipPath={`url(#${id})`}><path className="change-state-mark__wave" d="M-256 164q32-12 64 0t64 0t64 0t64 0t64 0t64 0t64 0t64 0v100H-256Z" /></g>}
      {(state.stage === "ready" || state.stage === "done") && <path fill="currentColor" d={mountain} />}
      {state.stage === "ready" && <path className="change-state-mark__seam" d="M120 194h98" />}
    </svg>
    {running && state.attention && <AttentionMark label={attentionLabel} />}
  </span>;
}
