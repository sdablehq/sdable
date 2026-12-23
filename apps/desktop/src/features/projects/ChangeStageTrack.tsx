import type { ReactNode } from "react";
import type { ChangeStage } from "../../types/change";
import { MAIN_STAGES } from "./changeLifecycle";

export function ChangeStageTrack({ stage, stageLabel, stageTime }: {
  stage: ChangeStage;
  stageLabel: (stage: ChangeStage) => string;
  stageTime?: (stage: ChangeStage) => ReactNode;
}) {
  const currentMainIndex = MAIN_STAGES.indexOf(stage);
  const displayLabel = (item: ChangeStage) => item === "Running" ? "Active" : stageLabel(item);
  return <header className="stage-book__chrome">
    <nav className={`stage-book__process stage-book__process--${stage.toLowerCase()}`} aria-label={stageLabel(stage)}>
      {stage === "Cancelled" ? <div className="stage-book__cancelled-only">
        <span className="stage-book__stage" aria-current="step">
          <span className="stage-book__label">{displayLabel("Cancelled")}</span>
          {stageTime?.("Cancelled")}
        </span>
      </div> : <ol className="stage-book__track">
        {MAIN_STAGES.map((item, index) => {
          const isCurrent = item === stage;
          const isBeforeCurrent = index < currentMainIndex;
          return <li className={`${isCurrent ? "is-current" : ""}${isBeforeCurrent ? " is-before-current" : ""}`} aria-current={isCurrent ? "step" : undefined} key={item}>
            <span className="stage-book__stage">
              <span className="stage-book__label">{displayLabel(item)}</span>
              {(isCurrent || isBeforeCurrent) && stageTime?.(item)}
            </span>
          </li>;
        })}
      </ol>}
    </nav>
  </header>;
}
