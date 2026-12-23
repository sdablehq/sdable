import { afterEach, expect, test } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { ChangeStageTrack } from "./ChangeStageTrack";
import "./changeWorkspace.scss";
import "../../styles/app.scss";
import type { ChangeStage } from "../../types/change";

let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanup(); container?.remove(); container = undefined; });

function renderStage(stage: ChangeStage) {
  container = document.body.appendChild(document.createElement("div"));
  container.style.width = "640px";
  return render(
    <div className="change-workspaces" data-view="detail">
      <ChangeStageTrack stage={stage} stageLabel={value => value} />
    </div>, { container: container! });
}

test("阶段线居中只读显示 Active，Active 与 Ready 使用同一强调色", async () => {
  await renderStage("Running");
  const chrome = container!.querySelector<HTMLElement>(".stage-book__chrome")!;
  const process = container!.querySelector<HTMLElement>(".stage-book__process")!;
  const labels = [...container!.querySelectorAll(".stage-book__label")].map(node => node.textContent);
  expect(labels).toEqual(["Draft", "Active", "Ready", "Done"]);
  expect(container!.querySelector("button")).toBeNull();
  expect(container!.querySelector("time")).toBeNull();
  expect(container!.querySelector("nav")!.getAttribute("aria-label")).toBe("Running");
  const box = process.getBoundingClientRect();
  expect(Math.abs((box.left + box.right) / 2 - (chrome.getBoundingClientRect().left + chrome.getBoundingClientRect().right) / 2)).toBeLessThanOrEqual(1);
  expect(getComputedStyle(container!.querySelector<HTMLElement>(".stage-book__stage")!).alignItems).toBe("center");
  const runningNode = container!.querySelector<HTMLElement>(".stage-book__track li.is-current .stage-book__label")!;
  expect(container!.querySelector(".stage-book__node")).toBeNull();
  const runningColor = getComputedStyle(runningNode).color;
  expect(runningColor).toBe("rgb(11, 129, 122)");
  await cleanup();
  container?.remove();
  container = undefined;

  await renderStage("Ready");
  const readyNode = container!.querySelector<HTMLElement>(".stage-book__track li.is-current .stage-book__label")!;
  expect(getComputedStyle(readyNode).color).toBe(runningColor);
  const reached = container!.querySelectorAll(".stage-book__track li.is-before-current");
  expect(reached).toHaveLength(2);
  const current = container!.querySelector<HTMLElement>(".stage-book__track li.is-current")!;
  expect(current.textContent).toBe("Ready");
});

test("Cancelled 只显示单个居中灰色标签，无连线空列", async () => {
  await renderStage("Cancelled");
  const chrome = container!.querySelector<HTMLElement>(".stage-book__chrome")!;
  const stage = container!.querySelector<HTMLElement>(".stage-book__stage")!;
  expect(container!.querySelectorAll(".stage-book__label")).toHaveLength(1);
  expect(container!.querySelector(".stage-book__track")).toBeNull();
  const label = container!.querySelector<HTMLElement>(".stage-book__label")!;
  expect(label.textContent).toBe("Cancelled");
  const typography = getComputedStyle(label);
  expect(typography.fontWeight).toBe("650");
  expect(parseFloat(typography.lineHeight) / parseFloat(typography.fontSize)).toBeCloseTo(1.45, 2);
  expect(container!.querySelectorAll(".stage-book__track li")).toHaveLength(0);
  const box = stage.getBoundingClientRect();
  expect(Math.abs((box.left + box.right) / 2 - (chrome.getBoundingClientRect().left + chrome.getBoundingClientRect().right) / 2)).toBeLessThanOrEqual(1);
  expect(getComputedStyle(label).color).toBe(getComputedStyle(stage).color);
});
