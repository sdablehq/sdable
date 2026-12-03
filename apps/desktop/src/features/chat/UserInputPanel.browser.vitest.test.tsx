import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { UserInputPanel } from "./UserInputPanel";
import "../../styles/app.scss";

let host: HTMLDivElement;

const respond = vi.fn(async () => {});
beforeEach(async () => {
  respond.mockClear();
  host = document.body.appendChild(document.createElement("div"));

  await renderReact(<UserInputPanel locale="en-US" onRespond={respond} request={{
    requestId: "question", sessionId: "session", turnId: "turn", questions: [
      { id: "window", header: "Window", question: "How should Board open?", options: [{ label: "Fill desktop" }, { label: "Fullscreen" }] },
      { id: "reason", header: "Reason", question: "Why?", options: [{ label: "Focus" }] },
    ],
  }} />, { container: host! });
});
afterEach(async () => { await cleanupReact();  });

test("questions submit selected and custom answers by question identity", async () => {
  await expect.element(page.getByRole("button", { name: "Send", exact: true })).toBeDisabled();
  await userEvent.click(page.getByRole("radio", { name: /Fill desktop/ }));
  await userEvent.fill(page.getByRole("textbox", { name: /Reason:/ }), "Keep this workspace");
  await userEvent.click(page.getByRole("button", { name: "Send", exact: true }));
  expect(respond).toHaveBeenCalledWith({ cancelled: false, answers: {
    window: { answers: ["Fill desktop"] }, reason: { answers: ["Keep this workspace"] },
  } }, false);
});

test("Escape cancels the pending question without submitting partial answers", async () => {
  await userEvent.click(page.getByRole("radio", { name: /Focus/ }));
  await userEvent.keyboard("{Escape}");
  expect(respond).toHaveBeenCalledWith({ cancelled: true, answers: {} }, false);
});
