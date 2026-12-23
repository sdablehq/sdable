import type { ChangeStage } from "../../types/change";
import { formatChangeTime, stageEntryTime, type ChangeTemporalFacts } from "./changeTemporalFacts";
import "./changeTimes.scss";

export function ChangeTimes({ change, stage, mode = "board" }: {
  change: ChangeTemporalFacts;
  stage?: ChangeStage;
  mode?: "board" | "detail" | "track";
}) {
  const done = mode === "board" && change.stage === "Done";
  const formatted = formatChangeTime(
    stageEntryTime(change, stage ?? change.stage),
    done || mode === "track" ? "detail" : mode === "board" && change.stage === "Cancelled" ? "cancelled" : mode,
  );
  if (!formatted.dateTime) return null;
  return <time className="change-times" dateTime={formatted.dateTime} title={formatted.text}>{done || mode === "track" ? formatted.text.slice(-5) : formatted.text}</time>;
}
