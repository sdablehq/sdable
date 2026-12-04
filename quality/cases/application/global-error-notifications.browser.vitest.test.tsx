import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/global-error-notifications/entry";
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
for (const theme of ["light", "dark"]) {
  test(`${theme}: message escapes panel layout and preserves input focus`, async () => {
    await mount(
      new URL(`${url}?theme=${theme}&locale=zh-CN`, "http://fixture.test")
        .search,
    );
    const input = page.getByRole("textbox", {
      name: "Independent input",
      exact: false,
    });
    await input.element().focus();
    await flushSync(() => (window as any).notify("layout"));
    const toast = page.getBySelector(".error-notification");
    await expect.element(toast).toBeVisible();
    await expect.element(input).toHaveFocus();
    await expect
      .poll(
        () =>
          page.getByTestId("constrained").getBySelector(".error-projection")
            .length,
      )
      .toBe(0);
    await expect(
      toast.getByRole("button", { name: "关闭错误提示", exact: false }),
    ).toBeInViewport();
    await expect(
      toast.getByRole("button", { name: "复制报错信息", exact: false }),
    ).toBeInViewport();
    await toast
      .getByRole("button", { name: "关闭错误提示", exact: false })
      .click();
    await expect.poll(() => toast.length).toBe(0);
    expect(document.activeElement?.closest(".error-notification")).toBeNull();
    await input.element().focus();
    await expect.element(input).toHaveFocus();
    await input.fill("Still editable");
    await expect.element(input).toHaveValue("Still editable");
  });
}
test("actual operations notify once, survive unmount and allow explicit success or a new failure", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const approve = page
    .getByTestId("constrained")
    .getByRole("button", { name: "Confirm and save plan", exact: true });
  await approve.click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(1);
  await expect
    .element(page.getByTestId("constrained").getBySelector(".error-projection"))
    .toBeVisible();
  await page
    .getBySelector(".error-notification")
    .getByRole("button", { name: "Dismiss error", exact: false })
    .click();
  expect(await (window as any).calls).toBe(1);
  await approve.click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(1);
  await flushSync(() =>
    (() => {
      (window as any).rejectActions = false;
    })(),
  );
  await approve.click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(1);
  await page
    .getBySelector(".error-notification")
    .getByRole("button", { name: "Dismiss error", exact: false })
    .click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(0);
  await flushSync(() =>
    (() => {
      (window as any).hold = true;
    })(),
  );
  await approve.click();
  await flushSync(() =>
    (() => {
      (window as any).hideSource();
      (window as any).failPending();
    })(),
  );
  await expect.element(page.getBySelector(".error-notification")).toBeVisible();
  await expect.poll(() => approve.length).toBe(0);
  expect(await (window as any).calls).toBe(4);
});
test("source identity groups notifications without dropping diagnostics or merging new failures", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      vi.spyOn(navigator.clipboard, "writeText").mockImplementation(
        async (value: string) => {
          (window as any).copied = value;
        },
      );
      (window as any).notify("same", "first observation");
      (window as any).notify("same", "second observation");
    })(),
  );
  const toast = page.getBySelector(".error-notification");
  await expect.poll(() => toast.length).toBe(1);
  await expect
    .element(toast.getBySelector(".error-projection__code"))
    .toHaveTextContent("40001");
  await toast
    .getByRole("button", { name: "Copy error details", exact: false })
    .click();
  const copied = await JSON.parse((window as any).copied);
  expect(copied.errorId).toBe("same");
  expect(copied.diagnosticData).toContain("first observation");
  expect(copied.causes[0].message).toBe("Original cause");
  expect(JSON.stringify(copied.additionalDiagnostics)).toContain(
    "second observation",
  );
  expect(JSON.stringify(copied.handlingErrors)).toContain("Cleanup failed");
  expect(JSON.stringify(copied)).not.toContain("abc123456789");
  await flushSync(() => (window as any).notify("another", "new execution"));
  await expect.poll(() => toast.length).toBe(2);
  await flushSync(() =>
    (() => {
      (window as any).plain();
      (window as any).plain();
    })(),
  );
  await expect.poll(() => toast.length).toBe(4);
  const plain = toast.filter({
    has: page
      .getBySelector(".error-projection__summary")
      .filter({ hasText: "A plain failure" }),
  });
  await expect.poll(() => plain.length).toBe(2);
  await expect
    .poll(() => plain.getBySelector(".error-projection__code").length)
    .toBe(0);
});
test("independent failures beyond the visible limit remain reachable without repeating actions", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const input = page.getByRole("textbox", {
    name: "Independent input",
    exact: false,
  });
  await input.fill("Keep this draft");
  await input.element().focus();
  await flushSync(() =>
    (async () => {
      for (let index = 0; index < 5; index++)
        await (window as any).runIndependent();
    })(),
  );
  const toasts = page.getBySelector(".error-notification");
  const visible = page.getBySelector(".error-notification:visible");
  await expect.poll(() => toasts.length).toBe(5);
  await expect.poll(() => visible.length).toBe(3);
  await expect.element(input).toHaveFocus();
  await expect.element(input).toHaveValue("Keep this draft");
  const viewed = new Set<string>();
  for (let remaining = 5; remaining > 0; remaining--) {
    await expect.poll(() => visible.length).toBe(Math.min(3, remaining));
    const toast = visible.first();
    viewed.add(
      (await toast.getBySelector(".error-projection__heading strong").element()
        .textContent)!,
    );
    await toast
      .getByRole("button", { name: "Dismiss error", exact: false })
      .click();
    await expect.poll(() => toasts.length).toBe(remaining - 1);
  }
  expect([...viewed].sort()).toEqual(
    [1, 2, 3, 4, 5].map((index) => "Independent action " + index),
  );
  expect(await (window as any).calls).toBe(5);
});
test("navigation preserves an existing notification while reopening history does not publish it", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await page
    .getByTestId("constrained")
    .getByRole("button", { name: "Confirm and save plan", exact: true })
    .click();
  const toast = page.getBySelector(".error-notification");
  await expect.poll(() => toast.length).toBe(1);
  await flushSync(() => (window as any).navigate("history"));
  await expect.element(page.getByTestId("route")).toHaveTextContent("history");
  await expect
    .poll(
      () =>
        page
          .getByTestId("constrained")
          .getByRole("button", { name: "Confirm and save plan", exact: true })
          .length,
    )
    .toBe(0);
  await expect.poll(() => toast.length).toBe(1);
  for (let index = 0; index < 2; index++) {
    await page
      .getByRole("button", { name: "Toggle history", exact: false })
      .click();
    await expect
      .element(page.getByTestId("history").getBySelector(".error-projection"))
      .toBeVisible();
    await expect.poll(() => toast.length).toBe(1);
    await page
      .getByRole("button", { name: "Toggle history", exact: false })
      .click();
  }
  await flushSync(() => (window as any).navigate("work"));
  await expect
    .element(
      page
        .getByTestId("constrained")
        .getByRole("button", { name: "Confirm and save plan", exact: true }),
    )
    .toBeVisible();
  await expect.poll(() => toast.length).toBe(1);
  await toast
    .getByRole("button", { name: "Dismiss error", exact: false })
    .click();
  await expect.poll(() => toast.length).toBe(0);
  expect(await (window as any).calls).toBe(1);
});
test("page and notification remain operable without the native Popover API", async () => {
  const showPopover = Object.getOwnPropertyDescriptor(
    HTMLElement.prototype,
    "showPopover",
  );
  const hidePopover = Object.getOwnPropertyDescriptor(
    HTMLElement.prototype,
    "hidePopover",
  );
  Object.defineProperty(HTMLElement.prototype, "showPopover", {
    configurable: true,
    value: undefined,
  });
  Object.defineProperty(HTMLElement.prototype, "hidePopover", {
    configurable: true,
    value: undefined,
  });
  try {
    expect((document.createElement("div") as unknown as { showPopover?: unknown }).showPopover).toBeUndefined();
    await mount(new URL(url, "http://fixture.test").search);
    const input = page.getByRole("textbox", {
      name: "Independent input",
      exact: false,
    });
    await expect.element(input).toBeVisible();
    await input.fill("Keep this draft");
    await expect.poll(() => page.getBySelector(".error-notification").length).toBe(0);
    await flushSync(() => (window as any).notify("without-popover"));
    const toast = page.getBySelector(".error-notification");
    await expect.element(toast).toBeVisible();
    await expect.element(input).toHaveValue("Keep this draft");
    await toast
      .getByRole("button", { name: "Dismiss error", exact: false })
      .click();
    await expect.poll(() => toast.length).toBe(0);
    await input.fill("Still editable");
    await expect.element(input).toHaveValue("Still editable");
  } finally {
    if (showPopover)
      Object.defineProperty(HTMLElement.prototype, "showPopover", showPopover);
    if (hidePopover)
      Object.defineProperty(HTMLElement.prototype, "hidePopover", hidePopover);
  }
});
test("native modal permits message interactions and closing it retains the global message", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await page
    .getByRole("button", { name: "Open native modal", exact: false })
    .click();
  await page
    .getByRole("button", { name: "Fail in native modal", exact: false })
    .click();
  const toast = page.getBySelector(".error-notification");
  await expect.element(toast).toBeVisible();
  expect(toast.element().closest("dialog:modal")).not.toBeNull();
  await expect
    .poll(async () => (await toast.element().getBoundingClientRect())?.y)
    .toBe(16);
  await toast.getByText("View details", { exact: true }).click();
  await expect
    .element(toast.getBySelector(".error-projection__detail-body"))
    .toBeVisible();
  await toast.getByText("Hide details", { exact: true }).click();
  await page
    .getByRole("button", { name: "Close native modal", exact: true })
    .click();
  await expect.element(page.getBySelector("dialog")).not.toBeVisible();
  await expect.poll(() => toast.element().closest("dialog:modal") === null).toBe(true);
  await expect.element(toast).toBeVisible();
  await expect
    .poll(async () => (await toast.element().getBoundingClientRect())?.y)
    .toBe(16);
  await toast
    .getByRole("button", { name: "Dismiss error", exact: false })
    .click();
  await expect.poll(() => toast.length).toBe(0);
});
test("an unclosed message moves into the active modal and remains readable after it closes", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() => (window as any).notify("before-modal"));
  const toast = page.getBySelector(".error-notification");
  await expect.element(toast).toBeVisible();
  expect(toast.element().closest("dialog:modal")).toBeNull();
  await page
    .getByRole("button", { name: "Open native modal", exact: false })
    .click();
  await expect.poll(() => toast.element().closest("dialog:modal") !== null).toBe(true);
  await expect.element(toast).toBeVisible();
  await toast.getByText("View details", { exact: true }).click();
  await expect
    .element(toast.getBySelector(".error-projection__detail-body"))
    .toBeVisible();
  await toast.getByText("Hide details", { exact: true }).click();
  await page
    .getByRole("button", { name: "Close native modal", exact: true })
    .click();
  await expect.poll(() => toast.element().closest("dialog:modal") === null).toBe(true);
  await expect.element(toast).toBeVisible();
  await toast
    .getByRole("button", { name: "Dismiss error", exact: false })
    .click();
  await expect.poll(() => toast.length).toBe(0);
  expect(await (window as any).calls).toBe(0);
  await page
    .getByTestId("constrained")
    .getByRole("button", { name: "Confirm and save plan", exact: true })
    .click();
  await expect.poll(() => page.getBySelector(".error-notification").length).toBe(1);
  expect(await (window as any).calls).toBe(1);
});
test("notification outlet failure keeps the page mounted and the original failure readable", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() => (window as any).breakNotifications());
  await expect.element(page.getByTestId("route")).toHaveTextContent("work");
  await expect
    .element(
      page
        .getByTestId("constrained")
        .getByRole("button", { name: "Confirm and save plan", exact: true }),
    )
    .toBeVisible();
  await page
    .getByTestId("constrained")
    .getByRole("button", { name: "Confirm and save plan", exact: true })
    .click();
  await expect
    .element(page.getByTestId("constrained").getBySelector(".error-projection"))
    .toBeVisible();
  await page.getByRole("button", { name: "Toggle history", exact: false }).click();
  await expect
    .element(page.getByTestId("history").getBySelector(".error-projection"))
    .toBeVisible();
  expect(await (window as any).calls).toBe(1);
});
test("history stays local and a new clipboard failure notifies without replacing the original diagnostic", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await page
    .getByRole("button", { name: "Toggle history", exact: false })
    .click();
  await expect
    .element(page.getByTestId("history").getBySelector(".error-projection"))
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(0);
  await page
    .getByTestId("workspace-usage")
    .getByRole("button", { name: "Inspect workspace usage", exact: false })
    .click();
  const toast = page
    .getBySelector(".error-notification")
    .filter({
      has: page
        .getBySelector(".error-projection__code")
        .filter({ hasText: "40001" }),
    });
  await expect.element(toast).toBeVisible();
  await flushSync(() =>
    vi.spyOn(navigator.clipboard, "writeText").mockImplementation(async () => {
      throw Error("denied");
    }),
  );
  await toast
    .getByRole("button", { name: "Copy error details", exact: false })
    .click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(2);
  await expect
    .element(
      toast.getByRole("textbox", { name: "Error diagnostics", exact: false }),
    )
    .toBeVisible();
  await expect
    .element(
      toast.getByRole("textbox", { name: "Error diagnostics", exact: false }),
    )
    .toMatchTextContent("Original cause");
  await flushSync(() =>
    vi
      .spyOn(navigator.clipboard, "writeText")
      .mockImplementation(async (value: string) => {
        (window as any).copied = value;
      }),
  );
  await toast
    .getByRole("button", { name: "Copy error details", exact: false })
    .click();
  await expect
    .element(toast.getByRole("button", { name: "Copied", exact: false }))
    .toBeVisible();
  await toast
    .getByRole("button", { name: "Dismiss error", exact: false })
    .click();
  await expect.poll(() => toast.length).toBe(0);
  await page
    .getBySelector(".error-notification")
    .getByRole("button", { name: "Dismiss error", exact: false })
    .click();
  await expect
    .element(
      page
        .getByTestId("history")
        .getByRole("button", { name: "Retry blocked load", exact: false }),
    )
    .toBeVisible();
  expect(await ((window as any).retries ?? 0)).toBe(0);
  await page
    .getByRole("button", { name: "Toggle history", exact: false })
    .click();
  await page
    .getByRole("button", { name: "Toggle history", exact: false })
    .click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(0);
});
test("Agent question submission uses the same global surface and preserves answers for retry", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const answers = page.getByTestId("answers");
  await answers.getByRole("radio", { name: /One/, exact: false }).click();
  await answers.getByRole("button", { name: "Send", exact: true }).click();
  await expect.element(page.getBySelector(".error-notification")).toBeVisible();
  await expect
    .poll(() => answers.getBySelector(".error-projection").length)
    .toBe(0);
  await expect
    .element(answers.getByRole("radio", { name: /One/, exact: false }))
    .toBeChecked();
  await flushSync(() =>
    (() => {
      (window as any).rejectActions = false;
    })(),
  );
  await answers.getByRole("button", { name: "Send", exact: true }).click();
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(1);
  await page
    .getBySelector(".error-notification")
    .getByRole("button", { name: "Dismiss error", exact: false })
    .click();
  expect(await (window as any).calls).toBe(2);
});
test("opening a Markdown link reports through the shared application surface", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await page
    .getByRole("link", { name: /Open documentation/, exact: false })
    .click();
  await expect
    .element(
      page.getBySelector(".error-notification").getByLabelText("Code: 40001"),
    )
    .toBeVisible();
  await expect
    .poll(
      () =>
        page.getByTestId("link").getByRole("alert", { exact: false }).length,
    )
    .toBe(0);
  await expect
    .poll(() => page.getByTestId("link").getBySelector(".error-copy").length)
    .toBe(0);
  expect(await (window as any).calls).toBe(1);
});
test("native diagnostic copying waits for completion and retains selectable original diagnostics after failure", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      const w = window as unknown as {
        isTauri: boolean;
        __TAURI_INTERNALS__: {
          invoke: (
            command: string,
            args?: {
              text: string;
            },
          ) => Promise<unknown>;
        };
        nativeClipboard: {
          texts: string[];
          browserCalls: number;
          resolve?: () => void;
          reject?: () => void;
        };
        notify: (id: string) => void;
      };
      w.isTauri = true;
      w.nativeClipboard = { texts: [], browserCalls: 0 };
      const original = w.__TAURI_INTERNALS__.invoke;
      w.__TAURI_INTERNALS__.invoke = (command, args) => {
        if (command !== "plugin:clipboard-manager|write_text")
          return original(command, args);
        w.nativeClipboard.texts.push(args!.text);
        return new Promise<void>((resolve, reject) => {
          w.nativeClipboard.resolve = resolve;
          w.nativeClipboard.reject = () =>
            reject(new Error("Native clipboard unavailable"));
        });
      };
      vi.spyOn(navigator.clipboard, "writeText").mockImplementation(
        async () => {
          w.nativeClipboard.browserCalls++;
          throw new DOMException("WebView denied", "NotAllowedError");
        },
      );
      w.notify("native-copy-source");
    })(),
  );
  const source = page
    .getBySelector(".error-notification")
    .filter({
      has: page
        .getBySelector(".error-projection__code")
        .filter({ hasText: "40001" }),
    });
  const copy = source.getByRole("button", {
    name: "Copy error details",
    exact: false,
  });
  await copy.click();
  await expect.element(copy).toBeDisabled();
  await expect
    .poll(() => source.getByRole("status", { exact: false }).length)
    .toBe(0);
  await flushSync(() =>
    (
      window as unknown as {
        nativeClipboard: {
          reject: () => void;
        };
      }
    ).nativeClipboard.reject(),
  );
  await expect.element(copy).toBeEnabled();
  const diagnostic = source.getByRole("textbox", {
    name: "Error diagnostics",
    exact: false,
  });
  await expect.element(diagnostic).toBeVisible();
  const original = (diagnostic.element() as HTMLTextAreaElement).value;
  expect(JSON.parse(original).errorId).toBe("native-copy-source");
  expect(original).toContain("Original cause");
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(2);
  await expect
    .element(
      page
        .getBySelector(".error-notification")
        .filter({ hasText: "Native clipboard unavailable" })
        .first(),
    )
    .toBeVisible();
  await copy.click();
  await expect.element(copy).toBeDisabled();
  await expect.element(diagnostic).toHaveValue(original);
  await flushSync(() =>
    (
      window as unknown as {
        nativeClipboard: {
          resolve: () => void;
        };
      }
    ).nativeClipboard.resolve(),
  );
  await expect
    .element(source.getByRole("button", { name: "Copied", exact: false }))
    .toBeEnabled();
  await expect.poll(() => diagnostic.length).toBe(0);
  const observed = await (() => {
    const state = (
      window as unknown as {
        nativeClipboard: {
          texts: string[];
          browserCalls: number;
        };
      }
    ).nativeClipboard;
    return { texts: state.texts, browserCalls: state.browserCalls };
  })();
  expect(observed).toEqual({ texts: [original, original], browserCalls: 0 });
});
