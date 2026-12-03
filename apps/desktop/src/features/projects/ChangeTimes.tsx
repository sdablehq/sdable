import type { ChangeStage } from "../../types/change";
import { formatChangeTime, stageEntryTime, type ChangeTemporalFacts } from "./changeTemporalFacts";
import "./changeTimes.scss";

export function ChangeTimes({ change, stage, mode = "board" }: {
  change: ChangeTemporalFacts;
  stage?: ChangeStage;
  mode?: "board" | "detail";
}) {
  const formatted = formatChangeTime(
    stageEntryTime(change, stage ?? change.stage),
    mode === "board" && change.stage === "Cancelled" ? "cancelled" : mode,
  );
  if (!formatted.dateTime) return null;
  return <time className="change-times" dateTime={formatted.dateTime}>{formatted.text}</time>;
}
