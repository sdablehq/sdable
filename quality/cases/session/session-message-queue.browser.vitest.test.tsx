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
test("ordered rows withdraw original content into main composer and resubmit at tail", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["first", "second"]);
  await expect
    .poll(() => page.getBySelector(".assistant-composer__toolbar").length)
    .toBe(1);
  await expect
    .poll(() => page.getByRole("button", { name: "Send", exact: true }).length)
    .toBe(0);
  await expect
    .element(page.getByRole("button", { name: "Stop", exact: true }))
    .toBeVisible();
  const row = page.getBySelector(".session-message-queue__row").first();
  await expect(
    row.getByRole("button", { name: "Edit pending input", exact: true }),
  ).toHaveAccessibleName("Edit pending input");
  await expect(
    row.getByRole("button", { name: "Delete pending input", exact: true }),
  ).toHaveAccessibleName("Delete pending input");
  const input = page.getBySelector(".assistant-composer textarea");
  await input.fill("unrelated draft");
  await page
    .getByRole("button", { name: "Edit pending input", exact: false })
    .first()
    .click();
  await expect.element(input).toHaveValue("first");
  await expect.element(input).toHaveFocus();
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["second"]);
  await expect
    .poll(() => page.getBySelector(".session-message-queue textarea").length)
    .toBe(0);
  await input.fill("revised first");
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["second", "revised first"]);
  await input.fill("keep draft");
  await page
    .getByRole("button", { name: "Delete pending input", exact: false })
    .first()
    .click();
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["revised first"]);
  await expect.element(input).toHaveValue("keep draft");
});
test("queue failure event survives unrelated sessions and successful actions until dismissed", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await expect.poll(() => typeof window.queueEventHandler).toBe("function");
  await flushSync(() =>
    vi
      .spyOn(navigator.clipboard, "writeText")
      .mockImplementation(async (text: string) => {
        window.copiedError = text;
      }),
  );
  const error = page.getBySelector(".error-notification").filter({
    has: page.getByText("70043", { exact: true }),
  });
  const diagnostic = {
    code: 70043,
    message: "Queue operation failed",
    data: {
      errorId: "queue-failure",
      context: { source: "queue-dispatch" },
      sources: [{ code: "SOURCE_IO", message: "Original dispatch failure" }],
    },
  };
  await flushSync(() =>
    ((diagnostic) => {
      const emit = window.queueEventHandler;
      emit({ payload: { sessionId: "other-session", error: diagnostic } });
    })(diagnostic),
  );
  await expect
    .poll(
      () =>
        page.getBySelector(".session-message-queue .error-projection").length,
    )
    .toBe(0);
  await expect
    .poll(() => error.length)
    .toBe(1);
  await flushSync(() =>
    ((diagnostic) =>
      window.queueEventHandler({
        payload: { sessionId: "session", error: diagnostic },
      }))(diagnostic),
  );
  await expect
    .element(error.getBySelector(".error-projection__code"))
    .toHaveTextContent("70043");
  await error
    .getByRole("button", {
      name: /Copy error details|复制报错信息/,
      exact: false,
    })
    .click();
  await expect
    .poll(() => JSON.parse(window.copiedError).diagnosticData)
    .toContain("queue-dispatch");
  await expect
    .poll(() => JSON.parse(window.copiedError).causes[0]?.message)
    .toBe("Original dispatch failure");
  await flushSync(() => window.refresh());
  await expect.element(error).toBeVisible();
  await page
    .getByRole("button", { name: "Delete pending input", exact: false })
    .first()
    .click();
  await expect.poll(() => error.length).toBe(1);
  await error
    .getByRole("button", { name: /Dismiss error|关闭错误提示/, exact: false })
    .click();
  await expect.poll(() => error.length).toBe(0);
});
test("dispatch racing withdrawal preserves current draft and reports failure", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const input = page.getBySelector(".assistant-composer textarea");
  await input.fill("keep this draft");
  await flushSync(() =>
    (() => {
      window.hold = true;
    })(),
  );
  await page
    .getByRole("button", { name: "Edit pending input", exact: false })
    .first()
    .click();
  await expect
    .element(
      page
        .getByRole("button", { name: "Edit pending input", exact: false })
        .first(),
    )
    .toBeDisabled();
  await expect
    .element(page.getBySelector(".assistant-composer"))
    .toHaveAttribute("inert", "");
  await flushSync(() =>
    (() => {
      window.inputs[0]!.state = "dispatched";
      window.inputs[0]!.transcriptSequence = 1;
      window.refresh();
      window.release();
    })(),
  );
  await expect
    .element(page.getBySelector(".error-notification"))
    .toMatchTextContent("Message dispatch already started");
  await expect.element(input).toHaveValue("keep this draft");
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["second"]);
  await expect
    .element(page.getBySelector(".assistant-composer"))
    .not.toHaveAttribute("inert", "");
});
test("failed withdrawal can retry and restores exact multiline content and images", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const original = "  original\nsecond line  ";
  const image =
    "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII=";
  await flushSync(() =>
    (({ original, image }) => {
      const w = window;
      w.inputs[0]!.input = {
        ...w.inputs[0]!.input,
        content: original,
        images: [image],
      };
      w.reject = true;
      w.refresh();
    })({ original, image }),
  );
  const input = page.getBySelector(".assistant-composer textarea");
  await input.fill("existing");
  await page
    .getByRole("button", { name: "Edit pending input", exact: false })
    .first()
    .click();
  await expect.element(page.getBySelector(".error-notification")).toBeVisible();
  await expect.element(input).toHaveValue("existing");
  await expect
    .poll(() => page.getBySelector(".session-message-queue__row").length)
    .toBe(2);
  await flushSync(() =>
    (() => {
      window.reject = false;
    })(),
  );
  await page
    .getByRole("button", { name: "Edit pending input", exact: false })
    .first()
    .click();
  await expect.element(input).toHaveValue(original);
  await expect
    .poll(() => page.getBySelector(".assistant-composer__attachment").length)
    .toBe(1);
  await expect
    .poll(() =>
      ((image: HTMLImageElement) => image.naturalWidth)(
        page
          .getBySelector(".assistant-composer__attachment img")
          .element() as HTMLImageElement,
      ),
    )
    .toBe(1);
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  const sent = await window.calls.find(
    (c) => c.command === "enqueue_session_message",
  );
  const admitted = readMessageInput(sent?.args?.input);
  expect(admitted.content).toBe(original);
  expect(admitted.images).toEqual([image]);
});
test("挂起的旧队列仅经明确操作恢复", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      window.paused = true;
      window.pauseReason = "interrupted";
      window.inputs.forEach((item) => {
        item.state = "suspended";
      });
      window.refresh();
    })(),
  );
  await expect
    .element(
      page.getByRole("button", {
        name: "Resume earlier messages",
        exact: false,
      }),
    )
    .toBeVisible();
  const pause = page.getBySelector(".session-message-queue__pause");
  await expect
    .element(pause)
    .toMatchTextContent(
      "Earlier messages held because you interrupted the current response",
    );
  expect(
    await ((el) => el.parentElement?.firstElementChild === el)(pause.element()),
  ).toBe(true);
  expect(
    await ((el) =>
      el.getBoundingClientRect().width <
      el.parentElement!.getBoundingClientRect().width / 2)(
      pause.getByRole("button", { exact: false }).element(),
    ),
  ).toBe(true);
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["first", "second"]);
  await page
    .getByRole("button", { name: "Resume earlier messages", exact: false })
    .click();
  await expect
    .poll(
      () =>
        page.getByRole("button", {
          name: "Resume earlier messages",
          exact: false,
        }).length,
    )
    .toBe(0);
  expect(
    await window.calls.filter((c) => c.command === "resume_session_messages")
      .length,
  ).toBe(1);
});
test("long queued input expands in place without hiding attachments or replacing the draft", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      const w = window;
      w.inputs[0]!.input.content = "long queued message ".repeat(50) + "last line";
      w.inputs[0]!.input.images = ["data:image/png;base64,AA=="];
      w.refresh();
    })(),
  );
  const queue = page.getBySelector(".session-message-queue").element();
  queue.style.width = "320px";
  const draft = page.getBySelector(".assistant-composer textarea");
  await draft.fill("keep this draft");
  const content = page.getBySelector(".session-message-queue__content").first();
  await expect.poll(() => content.element().textContent?.endsWith("last line")).toBe(true);
  await expect
    .poll(() =>
      getComputedStyle(content.element()).getPropertyValue("white-space"),
    )
    .toBe("nowrap");
  await expect
    .poll(() =>
      getComputedStyle(content.element()).getPropertyValue("text-overflow"),
    )
    .toBe("ellipsis");
  expect(
    await ((el) => el.scrollWidth > el.clientWidth)(content.element()),
  ).toBe(true);
  const row = page.getBySelector(".session-message-queue__row").first();
  await expect(
    row.getByRole("button", { name: "Edit pending input", exact: true }),
  ).toBeInViewport();
  await expect(
    row.getByRole("button", { name: "Delete pending input", exact: true }),
  ).toBeInViewport();
  await expect.element(row.getByText("1 image")).toBeInViewport();
  const summary = row.getBySelector("summary").element();
  summary.focus();
  await userEvent.keyboard("{Enter}");
  const body = content.element();
  expect(body.scrollWidth).toBeLessThanOrEqual(body.clientWidth + 1);
  const end = document.createRange();
  const lastText = body.firstChild!;
  end.setStart(lastText, lastText.textContent!.length - "last line".length);
  end.setEndAfter(lastText);
  queue.scrollTop = end.getBoundingClientRect().bottom - queue.getBoundingClientRect().top + queue.scrollTop - queue.clientHeight;
  const bounds = end.getBoundingClientRect();
  expect(bounds.top).toBeGreaterThanOrEqual(queue.getBoundingClientRect().top - 1);
  expect(bounds.bottom).toBeLessThanOrEqual(queue.getBoundingClientRect().bottom + 1);
  await expect.element(draft).toHaveValue("keep this draft");
});
test("empty paused queue has no resume row and failure is not attributed to user interruption", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      const w = window;
      w.paused = true;
      w.pauseReason = "failed";
      w.inputs.forEach((item) => {
        item.state = "suspended";
      });
      w.refresh();
    })(),
  );
  await expect
    .element(page.getBySelector(".session-message-queue__pause"))
    .toMatchTextContent("Earlier messages held because execution failed");
  await expect
    .poll(
      () =>
        page.getByRole("button", { name: "Resume sending", exact: false })
          .length,
    )
    .toBe(0);
  await flushSync(() =>
    (() => {
      const w = window;
      w.inputs = [];
      w.refresh();
    })(),
  );
  await expect
    .poll(() => page.getBySelector(".session-message-queue__pause").length)
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getByRole("button", {
          name: "Resume earlier messages",
          exact: false,
        }).length,
    )
    .toBe(0);
});
test("Chinese interruption banner uses exact copy and compact play action above queued rows", async () => {
  await mount(new URL(url + "?locale=zh", "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      const w = window;
      w.paused = true;
      w.pauseReason = "interrupted";
      w.inputs.forEach((item) => {
        item.state = "suspended";
      });
      w.refresh();
    })(),
  );
  const pause = page.getBySelector(".session-message-queue__pause");
  await expect
    .element(pause.getBySelector(".session-message-queue__pause-content"))
    .toHaveTextContent("由于你中断了当前响应，旧消息已保留；新消息仍可执行");
  const resume = pause.getByRole("button", { name: "恢复旧消息", exact: true });
  await expect(resume).toBeInViewport();
  await expect.poll(() => resume.getBySelector("svg").length).toBe(1);
  await resume.click();
  await expect.poll(() => pause.length).toBe(0);
  await expect
    .poll(() =>
      page
        .getBySelector(".session-message-queue__content")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual(["first", "second"]);
});
