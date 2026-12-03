import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { mountFixture } from "./fixtures/composer-submission/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const container = document.body.appendChild(document.createElement("div"));
  container.id = "root";
  await mountFixture(container);
}

import type { AgentSubmissionResult } from "@desktop/features/chat/composerSubmission";
import type {
  AgentInitializationState,
  AgentPermissionMode,
  SessionEvent,
} from "@desktop/types/session";
declare const window: Window &
  typeof globalThis & {
    setMessages: (messages: SessionEvent[]) => void;
    finishSubmission: (
      kind: AgentSubmissionResult["kind"],
      keepRunning?: boolean,
    ) => void;
    setView: (patch: {
      initializationState?: AgentInitializationState;
      permissionModes?: AgentPermissionMode[];
      connectionRequired?: boolean;
    }) => void;
  };
for (const trigger of ["click", "enter"] as const) {
  test(`${trigger} clears before settlement and restores Markdown after admission failure`, async () => {
    await mount();
    const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
    const draft = "  - **original**\n    - nested  ";
    await input.fill(draft);
    if (trigger === "click")
      await page
        .getByRole("button", { name: "sendLabel", exact: true })
        .click();
    else await (input.element().focus(), userEvent.keyboard("{Enter}"));
    await expect.element(input).toHaveValue("");
    expect(await (window as any).calls).toEqual([{ text: draft, images: [] }]);
    await (window as any).finishSubmission("admission-failed");
    await expect.element(input).toHaveValue(draft);
  });
}
async function startRunning() {
  await mount();
  const input = page.getByPlaceholder("inputPlaceholder");
  await input.fill("initial");
  await page.getByRole("button", { name: "sendLabel", exact: true }).click();
  await window.finishSubmission("accepted", true);
  return input;
}
async function attachImage(name = "sample.png", bytes = imageBytes) {
  const picker = vi
    .spyOn(HTMLInputElement.prototype, "click")
    .mockImplementation(() => {});
  await page
    .getByRole("button", { name: "attachmentLabel", exact: true })
    .click();
  picker.mockRestore();
  await page
    .getBySelector("input[type=file]")
    .upload(
      new File(
        [Uint8Array.from(atob(bytes), (c) => c.charCodeAt(0))],
        name,
        { type: "image/png" },
      ),
    );
}

test("running Composer switches from pause to sending a text follow-up", async () => {
  const input = await startRunning();
  await input.fill(" \n  ");
  await expect
    .element(page.getByRole("button", { name: "stopLabel", exact: true }))
    .toBeVisible();
  await input.fill("follow-up");
  await expect
    .element(page.getByRole("button", { name: "sendLabel", exact: true }))
    .toBeEnabled();
  input.element().focus();
  await userEvent.keyboard("{Enter}");
  expect((window as any).calls).toEqual([
    { text: "initial", images: [] },
    { text: "follow-up", images: [] },
  ]);
});

test("image-only follow-up waits for preparation and returns to pause when removed", async () => {
  const input = await startRunning();
  await attachImage();
  const send = page.getByRole("button", { name: "sendLabel", exact: true });
  await expect.element(send).toBeEnabled();
  await window.setView({ initializationState: "initializing" });
  await expect.element(send).toBeDisabled();
  input.element().focus();
  await userEvent.keyboard("{Enter}");
  expect((window as any).calls).toEqual([{ text: "initial", images: [] }]);
  await window.setView({ initializationState: "ready" });
  await expect.element(send).toBeEnabled();
  await page
    .getByRole("button", { name: "removeAttachmentLabel", exact: true })
    .click();
  await expect
    .element(page.getByRole("button", { name: "stopLabel", exact: true }))
    .toBeVisible();
});
for (const restriction of [
  "model preparation",
  "permission",
  "connection",
] as const) {
  test(`running Composer keeps disabled send during ${restriction} and recovers`, async () => {
    await mount();
    const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
    const send = page.getByRole("button", { name: "sendLabel", exact: true });
    const stop = page.getByRole("button", { name: "stopLabel", exact: true });
    if (restriction === "connection") {
      await window.setView({ connectionRequired: true });
      await expect.element(send).toBeDisabled();
      await expect.poll(() => stop.length).toBe(0);
      await window.setView({ connectionRequired: false });
    }
    await input.fill("initial");
    await (input.element().focus(), userEvent.keyboard("{Enter}"));
    await window.finishSubmission("accepted", true);
    await ((reason) =>
      window.setView(
        reason === "model preparation"
          ? { initializationState: "initializing" }
          : reason === "permission"
            ? { permissionModes: [] }
            : { connectionRequired: true },
      ))(restriction);
    await expect.element(stop).toBeEnabled();
    await expect.poll(() => send.length).toBe(0);
    await input.fill("preserved follow-up");
    await expect.element(send).toBeDisabled();
    await expect.poll(() => stop.length).toBe(0);
    await ((button: HTMLButtonElement) => button.click())(
      send.element() as HTMLButtonElement,
    );
    await (input.element().focus(), userEvent.keyboard("{Enter}"));
    expect(await (window as any).calls).toEqual([
      { text: "initial", images: [] },
    ]);
    await expect.element(input).toHaveValue("preserved follow-up");
    await window.setView({
      initializationState: "ready",
      permissionModes: ["requestApproval", "approveForMe", "fullAccess"],
      connectionRequired: false,
    });
    await expect.element(send).toBeEnabled();
    await expect.poll(() => stop.length).toBe(0);
    await send.click();
    expect(await (window as any).calls).toEqual([
      { text: "initial", images: [] },
      { text: "preserved follow-up", images: [] },
    ]);
  });
}
test("failed old submission does not overwrite later input or another Composer", async () => {
  await mount();
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.fill("original");
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await expect.element(input).toHaveValue("");
  await input.fill("new draft");
  await expect
    .element(page.getByRole("button", { name: "sendLabel", exact: true }))
    .toBeDisabled();
  await expect
    .poll(
      () => page.getByRole("button", { name: "stopLabel", exact: true }).length,
    )
    .toBe(0);
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  expect(await (window as any).calls).toEqual([
    { text: "original", images: [] },
  ]);
  await (window as any).finishSubmission("admission-failed");
  await expect.element(input).toHaveValue("new draft");
  await expect
    .element(page.getByRole("button", { name: "sendLabel", exact: true }))
    .toBeEnabled();
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await (window as any).switchComposer();
  await input.fill("other session");
  await (window as any).finishSubmission("admission-failed");
  await expect.element(input).toHaveValue("other session");
});
test("durable execution failure does not restore an admitted message", async () => {
  await mount();
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.fill("already admitted");
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  await (window as any).finishSubmission("execution-failed");
  await expect.element(input).toHaveValue("");
});
test("admission failure restores the submitted attachment through the existing runtime", async () => {
  await mount();
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.fill("image draft");
  await attachImage();
  await expect
    .element(
      page
        .getBySelector(".assistant-composer__attachment")
        .filter({ hasText: "sample.png" }),
    )
    .toBeVisible();
  await page.getByRole("button", { name: "sendLabel", exact: true }).click();
  await expect.element(input).toHaveValue("");
  await expect
    .poll(
      () =>
        page
          .getBySelector(".assistant-composer__attachment")
          .filter({ hasText: "sample.png" }).length,
    )
    .toBe(0);
  await expect.poll(() => (window as any).calls?.[0]?.images.length).toBe(1);
  await (window as any).finishSubmission("admission-failed");
  await expect.element(input).toHaveValue("image draft");
  const restored = page
    .getBySelector(".assistant-composer__attachment")
    .filter({ hasText: "sample.png" });
  await expect.element(restored).toBeVisible();
  await expect
    .poll(() =>
      ((image: HTMLImageElement) => image.naturalWidth)(
        restored.getBySelector("img").element() as HTMLImageElement,
      ),
    )
    .toBeGreaterThan(0);
  await page.getByRole("button", { name: "sendLabel", exact: true }).click();
  await expect.poll(() => (window as any).calls?.length).toBe(2);
  expect(await (window as any).calls[1]).toEqual(
    await (window as any).calls[0],
  );
});
for (const [source, continued] of [
  ["- first", "- first\n- "],
  ["9. first", "9. first\n10. "],
  ["    * child", "    * child\n    * "],
] as const) {
  test(`Markdown continuation and native undo: ${source}`, async () => {
    await mount();
    const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
    await input.fill(source);
    await (input.element().focus(),
    userEvent.keyboard("{Shift>}{Enter}{/Shift}"));
    await expect.element(input).toHaveValue(continued);
    await (input.element().focus(), userEvent.keyboard("{Meta>}z{/Meta}"));
    await expect.element(input).toHaveValue(source);
    await (input.element().focus(),
    userEvent.keyboard("{Shift>}{Enter}{/Shift}"));
    await (input.element().focus(), userEvent.keyboard("{Enter}"));
    expect(await (window as any).calls[0].text).toBe(continued);
  });
}
test("Markdown indentation, empty item exit, and ordinary keyboard navigation", async () => {
  await mount();
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.fill("1. parent\n2. child");
  await (input.element().focus(), userEvent.keyboard("{Tab}"));
  await expect.element(input).toHaveValue("1. parent\n    1. child");
  await (input.element().focus(), userEvent.keyboard("{Shift>}{Tab}{/Shift}"));
  await expect.element(input).toHaveValue("1. parent\n2. child");
  await input.fill("- first\n- ");
  await (input.element().focus(),
  userEvent.keyboard("{Shift>}{Enter}{/Shift}"));
  await expect.element(input).toHaveValue("- first\n\n");
  await input.fill("ordinary");
  await (input.element().focus(), userEvent.keyboard("{Tab}"));
  await expect.element(input).not.toHaveFocus();
  await expect.element(input).toHaveValue("ordinary");
});
test("Markdown paste stays text and IME does not submit or transform", async () => {
  await mount();
  const markdown = "- one\n    - nested\n\n1. ordered\n    1. child";
  await ((text) => navigator.clipboard.writeText(text))(markdown);
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.element().focus();
  await (input.element().focus(), userEvent.keyboard("{Meta>}v{/Meta}"));
  await expect.element(input).toHaveValue(markdown);
  await input.element().dispatchEvent(
    new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      ...{ key: "Enter", shiftKey: true, isComposing: true },
    }),
  );
  await input.element().dispatchEvent(
    new KeyboardEvent("keydown", {
      bubbles: true,
      cancelable: true,
      ...{ key: "Enter", isComposing: true },
    }),
  );
  await expect.element(input).toHaveValue(markdown);
  expect((await (window as any).calls) ?? []).toEqual([]);
  await (input.element().focus(), userEvent.keyboard("{Enter}"));
  expect(await (window as any).calls[0].text).toBe(markdown);
});
for (const phase of [
  "standard composition",
  "processing before compositionstart",
  "WebKit confirmation after compositionend",
] as const) {
  test(`IME-owned keys: ${phase}`, async () => {
    await mount();
    const input = page.getByPlaceholder("inputPlaceholder");
    const draft = "- 拼音";
    await input.fill(draft);
    const target = input.element();
    const composition = (type: string) =>
      target.dispatchEvent(
        new CompositionEvent(type, { bubbles: true, data: "拼音" }),
      );
    if (phase !== "processing before compositionstart") {
      composition("compositionstart");
      composition("compositionupdate");
    }
    if (phase === "WebKit confirmation after compositionend")
      composition("compositionend");
    for (const key of ["Enter", "Tab"]) {
      for (const shiftKey of [false, true]) {
        const allowed = target.dispatchEvent(
          new KeyboardEvent("keydown", {
            key,
            shiftKey,
            bubbles: true,
            cancelable: true,
            isComposing: phase === "standard composition",
            keyCode:
              phase === "standard composition"
                ? key === "Enter"
                  ? 13
                  : 9
                : 229,
          }),
        );
        expect(allowed, "IME keeps the native key action").toBe(true);
      }
    }
    expect((window as any).calls).toEqual([]);
    await expect.element(input).toHaveValue(draft);
    if (phase === "standard composition") composition("compositionend");
    target.dispatchEvent(
      new KeyboardEvent("keyup", { bubbles: true, key: "Enter", keyCode: 13 }),
    );
    target.focus();
    await userEvent.keyboard("{Enter}");
    await expect.element(input).toHaveValue("");
    expect((window as any).calls).toEqual([{ text: draft, images: [] }]);
  });
}
test("unsupported editing command leaves selection and native newline intact", async () => {
  await mount();
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.fill("- ");
  vi.spyOn(document, "execCommand").mockReturnValue(false);
  await (input.element().focus(),
  userEvent.keyboard("{Shift>}{Enter}{/Shift}"));
  await expect.element(input).toHaveValue("- \n");
});
test("running empty Composer shows pause and cancellation restores idle send", async () => {
  await mount();
  const send = page.getByRole("button", { name: "sendLabel", exact: true });
  const stop = page.getByRole("button", { name: "stopLabel", exact: true });
  await expect.element(send).toBeDisabled();
  await expect.poll(() => stop.length).toBe(0);
  await page.getByPlaceholder("inputPlaceholder", { exact: false }).fill("run");
  await send.click();
  await expect.element(stop).toBeEnabled();
  await expect.poll(() => send.length).toBe(0);
  await stop.click();
  expect(await (window as any).stopped).toBe(true);
  await expect.poll(() => stop.length).toBe(0);
  await expect.element(send).toBeDisabled();
  await (window as any).finishSubmission("admission-failed");
  await expect.element(send).toBeEnabled();
});
const imageBytes =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII=";
test("image preview keeps decoded pixels through refresh and releases its File URL", async () => {
  const create = vi.spyOn(URL, "createObjectURL");
  const revoke = vi.spyOn(URL, "revokeObjectURL");
  await mount();
  await attachImage();
  const preview = page.getBySelector(".assistant-composer__attachment img");
  await expect.element(preview).toBeVisible();
  await expect
    .poll(() =>
      ((image: HTMLImageElement) => image.naturalWidth)(
        preview.element() as HTMLImageElement,
      ),
    )
    .toBe(1);
  const attachment = page.getBySelector(".assistant-composer__attachment");
  await expect.element(attachment.getByText("sample.png")).toBeVisible();
  await expect.element(attachment.getByRole("button")).toBeVisible();
  const row = attachment.element().getBoundingClientRect();
  const thumb = preview.element().getBoundingClientRect();
  expect(row.top).toBe(thumb.top);
  expect(row.bottom).toBe(thumb.bottom);
  const firstBlock = page.getBySelector(".assistant-composer__block").first();
  expect(firstBlock.element().getBoundingClientRect().bottom).toBe(row.top);
  const src = await preview.element().getAttribute("src");
  await page
    .getByPlaceholder("inputPlaceholder", { exact: false })
    .fill("refresh the composer");
  await window.setView({ initializationState: "initializing" });
  await window.setView({ initializationState: "ready" });
  await expect.element(preview).toHaveAttribute("src", src!);
  await page
    .getByRole("button", { name: "removeAttachmentLabel", exact: true })
    .click();
  await expect.poll(() => preview.length).toBe(0);
  expect(create).toHaveBeenCalledOnce();
  expect(revoke).toHaveBeenCalledExactlyOnceWith(src);
});
const userImage = (images: string[]): SessionEvent => ({
  eventId: "user:image",
  sequence: 1,
  source: "composer",
  kind: "userMessage",
  content: "  **literal input**  ",
  parts: [],
  images,
});
const goodImage = `data:image/png;base64,${imageBytes}`;
const userMessage = () => page.getBySelector(".assistant-message--user");
const decodedWidth = () =>
  (userMessage().getBySelector("img").element() as HTMLImageElement)
    .naturalWidth;

test("user message keeps literal text and a decoded image after refresh", async () => {
  await mount();
  window.setMessages([userImage([goodImage])]);
  await expect.poll(decodedWidth).toBe(1);
  await expect.element(userMessage()).toMatchTextContent("**literal input**");
  window.setMessages([userImage([goodImage])]);
  await expect.poll(() => userMessage().getBySelector("img").length).toBe(1);
  await expect.poll(decodedWidth).toBe(1);
});

test("image decode failure stays isolated across refresh and recovers with a new source", async ({
  onTestFinished,
}) => {
  const failures: string[] = [];
  const controller = new AbortController();
  onTestFinished(() => controller.abort());
  window.addEventListener(
    "error",
    (event) => {
      if (
        event.target instanceof HTMLImageElement &&
        event.target.closest(".assistant-message--user")
      )
        failures.push(event.target.src);
    },
    { capture: true, signal: controller.signal },
  );
  await mount();
  const broken = "data:image/png;base64,broken";
  window.setMessages([userImage([broken, goodImage])]);
  await expect
    .element(userMessage().getByText("Image unavailable", { exact: true }))
    .toBeVisible();
  await expect.poll(decodedWidth).toBe(1);
  window.setMessages([userImage([broken, goodImage])]);
  await expect
    .poll(
      () =>
        userMessage().getByText("Image unavailable", { exact: true }).length,
    )
    .toBe(1);
  expect(failures).toEqual([broken]);
  window.setMessages([userImage([goodImage])]);
  await expect
    .poll(
      () =>
        userMessage().getByText("Image unavailable", { exact: true }).length,
    )
    .toBe(0);
  await expect.poll(decodedWidth).toBe(1);
});

test("text on both sides of an image keeps its cursor order through send", async () => {
  await mount();
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.fill("A");
  await attachImage();
  await expect.poll(() => page.getBySelector(".assistant-composer__block").length).toBe(2);
  const blocks = page.getBySelector(".assistant-composer__block").elements();
  expect((blocks[0]!.querySelector("textarea") as HTMLTextAreaElement).value).toBe("A");
  const attachment = blocks[1]!.querySelector(".assistant-composer__attachment")!.getBoundingClientRect();
  const followingInput = blocks[1]!.querySelector("textarea")!.getBoundingClientRect();
  expect(followingInput.top).toBe(attachment.bottom);
  expect(followingInput.left).toBe(input.element().getBoundingClientRect().left);
  await userEvent.keyboard("B");
  await page.getByRole("button", { name: "sendLabel", exact: true }).click();
  await expect.poll(() => (window as any).calls?.length).toBe(1);
  expect((window as any).calls[0]).toMatchObject({ text: "AB", imageOffsets: [1] });
  expect((window as any).calls[0].images).toHaveLength(1);
});

test("user bubble keeps A, image, B order and opens the matching original in a preview overlay", async () => {
  await mount();
  const ordered = { ...userImage([goodImage]), content: "AB", imageOffsets: [1] };
  window.setMessages([ordered]);
  const user = userMessage();
  await expect.poll(() => user.getBySelector("img").length).toBe(1);
  const parts = [...user.element().querySelectorAll("p, img")].map(node => node.tagName === "IMG" ? "image" : node.textContent);
  expect(parts).toEqual(["A", "image", "B"]);
  const [before, after] = user.getBySelector("p").elements();
  const imageBox = user.getBySelector("img").element().getBoundingClientRect();
  expect(before!.getBoundingClientRect().bottom).toBe(imageBox.top);
  expect(after!.getBoundingClientRect().top).toBe(imageBox.bottom);
  const scrollBefore = window.scrollY;
  await page.getBySelector(".assistant-message--user img").click();
  await expect.poll(() => page.getBySelector(".ant-image-preview").length).toBeGreaterThan(0);
  const previewImage = page.getBySelector(".ant-image-preview-img").element() as HTMLImageElement;
  const transform = () => previewImage.style.transform;
  const beforeZoom = transform();
  previewImage.dispatchEvent(new WheelEvent("wheel", { deltaY: -120, bubbles: true, cancelable: true }));
  await expect.poll(transform).not.toBe(beforeZoom);
  expect(previewImage.src).toBe(goodImage);
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => page.getBySelector(".ant-image-preview").length).toBe(0);
  expect(window.scrollY).toBe(scrollBefore);
  await expect.element(user).toMatchTextContent("AB");
});

test("an image inserted before an existing image keeps each attachment's ordered position", async () => {
  const secondImage = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
  await mount();
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.fill("AB");
  const first = input.element() as HTMLTextAreaElement;
  first.focus();
  await userEvent.keyboard("{Home}{ArrowRight}");
  await attachImage("first.png");
  await expect.poll(() => page.getBySelector(".assistant-composer__block").length).toBe(2);
  const start = page.getBySelector(".assistant-composer__block").elements()[0]!.querySelector("textarea") as HTMLTextAreaElement;
  start.focus();
  await userEvent.keyboard("{Home}");
  await attachImage("second.png", secondImage);
  await expect.poll(() => page.getBySelector(".assistant-composer__block").length).toBe(3);
  const blocks = page.getBySelector(".assistant-composer__block").elements();
  expect(blocks[0]!.querySelector("textarea")!.value).toBe("");
  expect(blocks[1]!.querySelector(".assistant-composer__attachment")!.textContent).toContain("second.png");
  expect(blocks[2]!.querySelector(".assistant-composer__attachment")!.textContent).toContain("first.png");
  await page.getByRole("button", { name: "sendLabel", exact: true }).click();
  await expect.poll(() => (window as any).calls?.length).toBe(1);
  expect((window as any).calls[0].imageOffsets).toEqual([0, 1]);
  expect((window as any).calls[0].images).toEqual([
    `data:image/png;base64,${secondImage}`,
    `data:image/png;base64,${imageBytes}`,
  ]);
});

test("a large preview image can be zoomed and dragged before returning to the message", async () => {
  const largeImage = `data:image/svg+xml,${encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" width="2400" height="1800"><rect width="2400" height="1800" fill="#3355aa"/><circle cx="1200" cy="900" r="500" fill="#ffcc33"/></svg>',
  )}`;
  await mount();
  window.setMessages([{ ...userImage([largeImage]), content: "large" }]);
  await page.getBySelector(".assistant-message--user img").click();
  await expect.poll(() => page.getBySelector(".ant-image-preview-img").length).toBe(1);
  const previewImage = page.getBySelector(".ant-image-preview-img").element() as HTMLImageElement;
  await expect.poll(() => previewImage.naturalWidth).toBe(2400);
  expect(previewImage.naturalWidth).toBeGreaterThan(window.innerWidth);
  const transform = () => previewImage.style.transform;
  previewImage.dispatchEvent(new WheelEvent("wheel", { deltaY: -180, bubbles: true, cancelable: true }));
  await expect.poll(transform).toContain("scale");
  const beforeDrag = transform();
  previewImage.dispatchEvent(new MouseEvent("mousedown", { button: 0, clientX: 300, clientY: 300, bubbles: true, cancelable: true }));
  await new Promise(requestAnimationFrame);
  await new Promise(requestAnimationFrame);
  window.dispatchEvent(new MouseEvent("mousemove", { clientX: 380, clientY: 350, bubbles: true }));
  await expect.poll(transform).not.toBe(beforeDrag);
  window.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => page.getBySelector(".ant-image-preview").length).toBe(0);
  await expect.element(userMessage()).toMatchTextContent("large");
});

test("an admission failure restores reversed image order and resends it unchanged", async () => {
  const secondImage = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
  await mount();
  const input = page.getByPlaceholder("inputPlaceholder", { exact: false });
  await input.fill("AB");
  const first = input.element() as HTMLTextAreaElement;
  first.focus();
  await userEvent.keyboard("{Home}{ArrowRight}");
  await attachImage("first.png");
  await expect.poll(() => page.getBySelector(".assistant-composer__block").length).toBe(2);
  const start = page.getBySelector(".assistant-composer__block").elements()[0]!.querySelector("textarea") as HTMLTextAreaElement;
  start.focus();
  await userEvent.keyboard("{Home}");
  await attachImage("second.png", secondImage);
  await expect.poll(() => page.getBySelector(".assistant-composer__block").length).toBe(3);
  await page.getByRole("button", { name: "sendLabel", exact: true }).click();
  await expect.poll(() => (window as any).calls?.length).toBe(1);
  const sent = (window as any).calls[0];
  await (window as any).finishSubmission("admission-failed");
  await expect.poll(() => page.getBySelector(".assistant-composer__block").length).toBe(3);
  await expect.poll(() => page.getBySelector(".assistant-composer__attachment").length).toBe(2);
  const restored = page.getBySelector(".assistant-composer__block").elements();
  expect(restored[1]!.querySelector(".assistant-composer__attachment")!.textContent).toContain("second.png");
  expect(restored[2]!.querySelector(".assistant-composer__attachment")!.textContent).toContain("first.png");
  await page.getByRole("button", { name: "sendLabel", exact: true }).click();
  await expect.poll(() => (window as any).calls?.length).toBe(2);
  expect((window as any).calls[1]).toEqual(sent);
});
