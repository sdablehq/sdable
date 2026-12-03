import "../../fixtures/browser/browser-component";
import { beforeEach, expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/session-establishment/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
import type { SessionEstablishmentBrowser } from "./fixtures/session-establishment/entry";
declare const window: Window & SessionEstablishmentBrowser;
beforeEach(async () => {
  await mount();
  await page.getByRole("button", { name: "打开空白会话", exact: true }).click();
  await expect
    .element(page.getBySelector(".assistant-composer textarea"))
    .toBeEnabled();
});
const historyCalls = () =>
  window.calls.filter((call) => call.command === "list_agent_events");
async function noHistoryError() {
  await expect
    .poll(
      () => page.getByText("暂时无法读取 Agent 历史。", { exact: true }).length,
    )
    .toBe(0);
  await expect
    .poll(() => page.getBySelector(".session-runtime-error").length)
    .toBe(0);
}
test("空白 Session 可编辑且不请求不存在的历史", async () => {
  const input = page.getBySelector(".assistant-composer textarea");
  await expect.element(input).toBeEnabled();
  await input.fill("尚未发送的输入");
  await expect.element(input).toHaveValue("尚未发送的输入");
  await flushSync(() => window.dispatchEvent(new Event("focus")));
  await expect.element(page.getByTestId("session")).toHaveTextContent("空白");
  expect(await historyCalls()).toEqual([]);
  await noHistoryError();
  expect(
    await window.calls.filter(
      (call) => call.command === "start_and_send_agent_message",
    ),
  ).toEqual([]);
  expect(await window.unexpectedCommands).toEqual([]);
});
test("首条生产发送经通知增量保留输入输出并在绑定后读取历史", async () => {
  const input = page.getBySelector(".assistant-composer textarea");
  await input.fill("请保留首条输入");
  await page.getBySelector(".assistant-composer__send").click();
  await expect.poll(() => Boolean(window.submission)).toBe(true);
  const sent = await window.submission;
  if (!sent) throw new Error("尚未观察到生产发送");
  expect(sent).toMatchObject({
    projectId: "project-establishment",
    content: "请保留首条输入",
    trigger: "changesNewSession",
  });
  await expect
    .element(page.getByText("请保留首条输入", { exact: true }))
    .toBeVisible();
  await flushSync(() => window.establish());
  await expect
    .element(page.getByTestId("session"))
    .toHaveTextContent("session-establishment");
  await expect
    .element(page.getByTestId("provider"))
    .toHaveTextContent("未绑定");
  await expect
    .element(page.getByTestId("history"))
    .toHaveTextContent("establishing");
  await expect.element(page.getByTestId("running")).toHaveTextContent("true");
  await expect
    .element(page.getByText("请保留首条输入", { exact: true }))
    .toBeVisible();
  await flushSync(() => window.delta(1, "已经到达的"));
  await expect
    .element(page.getByText("已经到达的", { exact: true }))
    .toBeVisible();
  await flushSync(() => window.delta(2, "实时输出"));
  await expect
    .element(page.getByText("已经到达的实时输出", { exact: true }))
    .toBeVisible();
  await expect
    .element(page.getByText("请保留首条输入", { exact: true }))
    .toBeVisible();
  await noHistoryError();
  const establishingReads = await historyCalls();
  expect(establishingReads.length).toBeGreaterThan(0);
  expect(
    establishingReads.every(
      (call) =>
        call.args.sessionId === "session-establishment" &&
        call.providerSessionId === null,
    ),
  ).toBe(true);
  await flushSync(() => window.bind());
  await expect
    .element(page.getByTestId("provider"))
    .toHaveTextContent("provider-established");
  await expect.element(page.getByTestId("history")).toHaveTextContent("loaded");
  await expect.element(page.getByTestId("running")).toHaveTextContent("false");
  await expect
    .poll(async () =>
      (await historyCalls()).some(
        (call) => call.providerSessionId === "provider-established",
      ),
    )
    .toBe(true);
  await expect
    .element(page.getByText("请保留首条输入", { exact: true }))
    .toBeVisible();
  await expect
    .element(page.getByText("已经到达的实时输出", { exact: true }))
    .toBeVisible();
  await noHistoryError();
  expect(
    await window.calls.filter(
      (call) => call.command === "start_and_send_agent_message",
    ),
  ).toHaveLength(1);
  const updates = await window.notifications
    .filter((item) => item.event === "sdable-agent-message-updated")
    .map((item) => item.payload);
  expect(
    updates.map((update) => [
      update.sessionId,
      update.streamSessionId,
      update.revision,
    ]),
  ).toEqual([
    ["session-establishment", sent.turnId, 1],
    ["session-establishment", sent.turnId, 2],
  ]);
  expect(await window.unexpectedCommands).toEqual([]);
});
