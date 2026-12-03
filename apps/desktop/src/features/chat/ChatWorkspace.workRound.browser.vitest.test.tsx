import { afterEach, expect, test } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import type { ReactNode } from "react";
import { ChatWorkspace } from "./ChatWorkspace";
import "../../styles/app.scss";
import "../projects/workRoundPresentation.scss";


afterEach(cleanupReact);

async function render(workRoundProgress?: ReactNode) {
  const container = document.body.appendChild(document.createElement("div"));
  container.style.cssText = "width:min(900px,100vw);height:600px;";

  await renderReact(<ChatWorkspace embedded scope="change" changeContext="Fix navigation" title="Session" chatLabel="Discussion"
    backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="Archive" sessionViews={[]}
    workRoundProgress={workRoundProgress}><div data-transcript style={{ height: "100%" }}>Transcript</div></ChatWorkspace>, { container });
  return container;
}

test("WorkRound 进度位于会话内容左侧，不替代 Transcript", async () => {
  const ui = await render(<nav className="work-round-progress" data-progress>进度</nav>);
  const progress = ui.querySelector<HTMLElement>("[data-progress]")!;
  const content = ui.querySelector<HTMLElement>(".chat-workspace__content")!;
  expect(progress.getBoundingClientRect().right).toBeLessThanOrEqual(content.getBoundingClientRect().left + 1);
  expect(ui.querySelector("[data-transcript]")?.textContent).toBe("Transcript");
  expect(content.getBoundingClientRect().width).toBeGreaterThan(0);
});

test("无 WorkRound 进度时不保留空列", async () => {
  const ui = await render(undefined);
  expect(ui.querySelector(".chat-workspace__content")?.getBoundingClientRect().width).toBe(ui.getBoundingClientRect().width);
});
