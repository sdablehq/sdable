import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/session-message-queue/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
const url = "http://fixture.test";
async function mount(search = "") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer, search);
}
import type { QueueFixtureState } from "./fixtures/session-message-queue/state";
import { readMessageInput } from "./fixtures/session-message-queue/input";
declare const window: Window & typeof globalThis & QueueFixtureState;
test("send is single flight and a late accepted result preserves newer draft", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      window.hold = true;
    })(),
  );
  const input = page.getBySelector(".assistant-composer textarea").first();
  await input.fill("submitted");
  await attachImage("submitted.png");
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect
    .poll(() => page.getByRole("button", { name: "Send", exact: true }).length)
    .toBe(0);
  await expect
    .element(page.getByRole("button", { name: "Stop", exact: true }))
    .toBeVisible();
  await input.fill("new draft");
  await attachImage("new-draft.png");
  await expect
    .element(page.getByRole("button", { name: "Send", exact: true }))
    .toBeDisabled();
  await expect
    .poll(() => page.getByRole("button", { name: "Stop", exact: true }).length)
    .toBe(0);
  await userEvent.click(
    page.getByRole("button", { name: "Send", exact: true }),
    { force: true },
  );
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await flushSync(() =>
    (() => {
      window.release();
    })(),
  );
  await expect.poll(() => page.getBySelector(".assistant-composer textarea").elements()
    .map(node => (node as HTMLTextAreaElement).value).join("")).toBe("new draft");
  await expect
    .poll(() => page.getBySelector(".assistant-composer__attachment").length)
    .toBe(1);
  await expect
    .element(page.getByRole("button", { name: "Send", exact: true }))
    .toBeEnabled();
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["first", "second", "submitted"]);
  await expectQueuedImage("submitted");
  expect(
    await window.calls.filter((c) => c.command === "enqueue_session_message")
      .length,
  ).toBe(1);
});
test("click sends an append to the Session queue without stopping the active Turn", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const send = page.getByRole("button", { name: "Send", exact: true });
  const stop = page.getByRole("button", { name: "Stop", exact: true });
  await expect.poll(() => send.length).toBe(0);
  const input = page.getBySelector(".assistant-composer textarea").first();
  await input.fill("append by click");
  await expect.element(send).toBeEnabled();
  await expect.poll(() => stop.length).toBe(0);
  await send.click();
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["first", "second", "append by click"]);
  await expect.element(input).toHaveValue("");
  await expect.poll(() => send.length).toBe(0);
  await expect.element(stop).toBeEnabled();
  expect(
    await window.calls
      .filter((c) => c.command === "enqueue_session_message")
      .map((c) => c.args?.input),
  ).toEqual([expect.objectContaining({ content: "append by click" })]);
  expect(
    await window.calls.filter((c) => c.command === "cancel_agent_turn"),
  ).toEqual([]);
  await stop.click();
  expect(
    await window.calls.filter((c) => c.command === "cancel_agent_turn"),
  ).toEqual([{ command: "cancel_agent_turn", args: { sessionId: "session" } }]);
});
for (const [capability, trigger] of [
  ["supported", "keyboard"],
  ["unsupported", "button"],
  ["unavailable", "keyboard"],
] as const) {
  test(`运行中 ${capability} 连接以 ${trigger} 普通发送，按 Host 结果定位`, async () => {
    await mount(new URL(url, "http://fixture.test").search);
    await flushSync(() =>
      ((capability) => {
        window.steering = {
          supported: capability !== "unsupported",
          available: capability === "supported",
        };
        if (capability === "supported") window.inputs.length = 0;
        window.refresh();
      })(capability),
    );
    const composer = page.getBySelector(".assistant-composer");
    await expect
      .poll(
        () =>
          composer.getByRole("combobox", {
            name: "Follow-up behavior",
            exact: false,
          }).length,
      )
      .toBe(0);
    await expect
      .poll(
        () =>
          composer.getByRole("button", { name: "Steer", exact: true }).length,
      )
      .toBe(0);
    const input = composer.getBySelector("textarea").first();
    await input.fill("change direction");
    await attachImage("direction.png");
    await expect
      .poll(
        () => composer.getBySelector(".assistant-composer__attachment").length,
      )
      .toBe(1);
    if (trigger === "button")
      await composer.getByRole("button", { name: "Send", exact: true }).click();
    else await (input.element().focus(), userEvent.keyboard("{Enter}"));
    await expect
      .poll(
        () =>
          window.calls.filter(
            (call) => call.command === "enqueue_session_message",
          ).length,
      )
      .toBe(1);
    const admissions = await window.calls.filter(
      (call) => call.command === "enqueue_session_message",
    );
    expect(admissions).toHaveLength(1);
    expect(admissions[0]!.args).not.toHaveProperty("steering");
    const admitted = readMessageInput(admissions[0]!.args?.input);
    expect(admitted).toEqual({
      content: "change direction",
      images: [imageData],
      model: "m",
      reasoningEffort: null,
      serviceTier: null,
      outputLocale: "en-US",
      permissionMode: "requestApproval",
    });
    expect(
      await window.calls.filter((call) => call.command.includes("steer")),
    ).toEqual([]);
    if (capability === "supported") {
      await expect
        .poll(
          () =>
            page.getBySelector(".assistant-message--user").filter({
              hasText: "change direction",
            }).length,
        )
        .toBe(1);
      await expect
        .poll(
          () =>
            page.getBySelector(".session-message-queue__content").filter({
              hasText: "change direction",
            }).length,
        )
        .toBe(0);
      expect(await window.deliveries).toEqual([
        { turnId: admissions[0]!.args?.turnId, input: admitted },
      ]);
    } else {
      await expect
        .poll(() =>
          page
            .getBySelector(".session-message-queue__content")
            .elements()
            .map((element) => element.textContent?.trim()),
        )
        .toEqual(["first", "second", "change direction"]);
      await expectQueuedImage("change direction");
      await expect
        .poll(
          () =>
            page.getBySelector(".assistant-message--user").filter({
              hasText: "change direction",
            }).length,
        )
        .toBe(0);
    }
  });
}
const imageData =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII=";
async function expectQueuedImage(text: string) {
  const row = page.getBySelector(".session-message-queue__row").filter({ hasText: text });
  await expect.element(row.getBySelector(".session-message-queue__images")).toHaveTextContent("1 image");
}

async function attachImage(name: string) {
  const bytes = Uint8Array.from(atob(imageData.split(",")[1]!), (character) =>
    character.charCodeAt(0),
  );
  const picker = vi
    .spyOn(HTMLInputElement.prototype, "click")
    .mockImplementation(() => {});
  await page.getByRole("button", { name: /Attach|添加附件/ }).click();
  try {
    await userEvent.upload(
      page.getBySelector('input[type="file"]'),
      new File([bytes], name, { type: "image/png" }),
    );
  } finally {
    picker.mockRestore();
  }
  await expect
    .poll(() => page.getBySelector(".assistant-composer__attachment").length)
    .toBe(1);
}
test("接纳拒绝恢复正文附件，丢失已接纳回执按消息身份回读且不重放", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const composer = page.getBySelector(".assistant-composer");
  const input = composer.getBySelector("textarea").first();
  const queueReadsBefore = await window.calls.filter(
    (call) => call.command === "list_session_messages",
  ).length;
  await input.fill("retry with image");
  await attachImage("retry.png");
  await flushSync(() =>
    (() => {
      window.reject = true;
    })(),
  );
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect.element(input).toHaveValue("retry with image");
  await expect
    .poll(
      () => composer.getBySelector(".assistant-composer__attachment").length,
    )
    .toBe(1);
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["first", "second"]);
  await expect
    .poll(
      () =>
        window.calls.filter((call) => call.command === "list_session_messages")
          .length,
    )
    .toBeGreaterThan(queueReadsBefore);
  await flushSync(() =>
    (() => {
      window.reject = false;
      window.loseReceipt = true;
    })(),
  );
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect.element(input).toHaveValue("");
  await expect
    .poll(
      () => composer.getBySelector(".assistant-composer__attachment").length,
    )
    .toBe(0);
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["first", "second", "retry with image"]);
  await expectQueuedImage("retry with image");
  const admissions = await window.calls.filter(
    (call) => call.command === "enqueue_session_message",
  );
  expect(admissions).toHaveLength(2);
  expect(admissions[0]!.args?.turnId).not.toBe(admissions[1]!.args?.turnId);
  expect(readMessageInput(admissions[1]!.args?.input).images).toEqual([
    imageData,
  ]);
  await flushSync(() => window.refresh());
  expect(
    await window.calls.filter(
      (call) => call.command === "enqueue_session_message",
    ).length,
  ).toBe(2);
  expect(
    await page
      .getBySelector(".session-message-queue__content")
      .elements()
      .map((element) => element.textContent),
  ).toEqual(["first", "second", "retry with image"]);
  await expectQueuedImage("retry with image");
});
test("admission failure restores draft and Host projection reconciles dispatch", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const input = page.getBySelector(".assistant-composer textarea").first();
  await flushSync(() =>
    (() => {
      window.reject = true;
    })(),
  );
  await input.fill("retry me");
  await page.getByRole("button", { name: "Send", exact: true }).click();
  await expect.element(input).toHaveValue("retry me");
  await flushSync(() =>
    (() => {
      window.reject = false;
    })(),
  );
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect.element(input).toHaveValue("");
  await flushSync(() =>
    (() => {
      window.inputs[0]!.state = "dispatched";
      window.inputs[0]!.transcriptSequence = 1;
      window.refresh();
    })(),
  );
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["second", "retry me"]);
});
test("published input stays out of queue and cannot be edited after preparation failure", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      const w = window;
      w.inputs[0]!.transcriptSequence = 0;
      w.paused = true;
      w.inputs[1]!.state = "suspended";
      w.refresh();
    })(),
  );
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["second"]);
  await expect
    .element(
      page.getByRole("button", {
        name: "Resume earlier messages",
        exact: true,
      }),
    )
    .toBeVisible();
});
test("原 Turn 仍在 Host 结算时，原消息回队并随下一 Turn 展示一次", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() => {
    window.steering = { supported: true, available: true };
    window.steerResult = "idle";
    window.inputs.length = 0;
    window.refresh();
  });
  const input = page.getBySelector(".assistant-composer textarea").first();
  await input.fill("carry into next turn");
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect.poll(() => window.inputs.at(-1)?.state).toBe("pending");
  const turnId = (await window.inputs.at(-1))!.turnId;
  expect(await window.running).toBe(true);
  expect(await window.queueError).toBeNull();
  const row = page.getBySelector(".session-message-queue__content").filter({ hasText: "carry into next turn" });
  await expect.poll(() => row.length).toBe(1);

  await flushSync(() => {
    window.running = false;
    const entry = window.inputs.find(item => item.turnId === turnId)!;
    entry.state = "dispatched";
    entry.revision++;
    entry.transcriptSequence = 10;
    window.refresh();
  });
  const userMessage = page.getBySelector(".assistant-message--user").filter({ hasText: "carry into next turn" });
  await expect.poll(() => userMessage.length).toBe(1);
  await expect.poll(() => row.length).toBe(0);
  const calls = await window.calls.filter(call => call.command === "enqueue_session_message" || call.command === "resume_session_messages");
  expect(calls.map(call => call.args?.turnId)).toEqual([turnId]);
});

test("投递未知时保留原文附件与真实诊断，刷新不自动重放", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      window.steering = { supported: true, available: true };
      for (const item of window.inputs) item.state = "suspended";
      window.paused = true;
      window.steerResult = "unknown";
      window.refresh();
    })(),
  );
  const input = page.getBySelector(".assistant-composer textarea").first();
  await input.fill("pending direction");
  await attachImage("direction.png");
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  const entry = page
    .getBySelector(".assistant-message--user")
    .filter({ hasText: "pending direction" });
  await expect.poll(() => entry.length).toBe(1);
  await expect
    .poll(
      () =>
        page.getBySelector(".session-message-queue__content").filter({
          hasText: "pending direction",
        }).length,
    )
    .toBe(0);
  await expect
    .element(page.getBySelector(".error-projection").first())
    .toMatchTextContent(
      "Delivery unknown",
    );
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["first", "second"]);
  const state = await window.inputs.at(-1);
  expect(state?.state).toBe("uncertain");
  expect(state?.input.content).toBe("pending direction");
  expect(state?.input.images).toEqual([imageData]);
  expect(await window.inputs[0]!.state).toBe("suspended");
  await flushSync(() => window.refresh());
  expect(
    await window.calls.filter(
      (call) => call.command === "enqueue_session_message",
    ).length,
  ).toBe(1);
  expect(
    await window.calls.filter((call) => call.command.includes("steer"))
      .length,
  ).toBe(0);
  const resume = page.getByRole("button", {
    ...{
      name: "Resume earlier messages",
    },
    exact: false,
  });
    await expect.element(resume).toBeDisabled();
    await expect
      .element(
        entry.getByRole("button", {
          name: "Edit pending input",
          exact: false,
        }),
      )
      .toBeDisabled();
    await input.fill("must not bypass uncertain");
    await (input.element().focus(), userEvent.keyboard("{Enter}"));
    await expect.element(input).toHaveValue("must not bypass uncertain");
    await expect
      .poll(() =>
        page
          .getBySelector(".session-message-queue__content")
          .elements()
          .map((element) => element.textContent?.trim()),
      )
      .toEqual(["first", "second"]);
    await entry
      .getByRole("button", { name: "Delete pending input", exact: false })
      .click();
    await expect.poll(() => entry.length).toBe(0);
  await expect.element(resume).toBeEnabled();
  expect(
    await window.calls.filter(
      (call) => call.command === "resume_session_messages",
    ),
  ).toEqual([]);
});
