import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/evidence-original/entry";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("originals load on selection and a late prior result cannot replace the selected material", async () => {
  await mount();
  expect(await (window as any).calls).toEqual([]);
  await flushSync(() => (window as any).selectEvidence("old"));
  await expect.poll(() => (window as any).calls.length).toBe(1);
  await flushSync(() => (window as any).selectEvidence("current"));
  await expect.poll(() => (window as any).calls.length).toBe(2);
  await flushSync(() =>
    (() => {
      (window as any).pending.current.resolve("Selected original");
      (window as any).pending.old.resolve("Old original");
    })(),
  );
  await expect
    .element(page.getByText("Selected original", { exact: true }))
    .toBeVisible();
  await expect
    .poll(() => page.getByText("Old original", { exact: true }).length)
    .toBe(0);
  expect(await (window as any).calls[1]).toEqual({
    command: "get_evidence_original",
    args: { projectId: "project", changeId: "change", evidenceId: "current" },
  });
});
test("failed original read remains an explicit error and reopening can recover", async () => {
  await mount();
  await flushSync(() => (window as any).selectEvidence("first"));
  await expect.poll(() => (window as any).calls.length).toBe(1);
  await flushSync(() =>
    (window as any).pending.first.reject("Original unavailable"),
  );
  await expect.element(page.getByRole("alert", { exact: false })).toBeVisible();
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await flushSync(() => (window as any).selectEvidence("first"));
  await expect.poll(() => (window as any).calls.length).toBe(2);
  await flushSync(() =>
    (window as any).pending.first.resolve("Recovered original"),
  );
  await expect
    .element(page.getByText("Recovered original", { exact: true }))
    .toBeVisible();
});
test("a new owner or content hash rejects both late success and late failure", async () => {
  await mount();
  await flushSync(() =>
    (window as any).selectEvidence(
      "same",
      "project-old",
      "change-old",
      "hash-old",
    ),
  );
  await expect.poll(() => (window as any).requests.length).toBe(1);
  await flushSync(() =>
    (window as any).selectEvidence(
      "same",
      "project-new",
      "change-new",
      "hash-new",
    ),
  );
  await expect.poll(() => (window as any).requests.length).toBe(2);
  await flushSync(() =>
    (() => {
      (window as any).requests[0].resolve("Old owner original");
      (window as any).requests[1].resolve("Current original");
    })(),
  );
  await expect
    .element(page.getByText("Current original", { exact: true }))
    .toBeVisible();
  await expect
    .poll(() => page.getByText("Old owner original", { exact: true }).length)
    .toBe(0);
  await flushSync(() =>
    (window as any).selectEvidence(
      "same",
      "project-new",
      "change-new",
      "hash-next",
    ),
  );
  await expect.poll(() => (window as any).requests.length).toBe(3);
  await expect
    .poll(() => page.getByText("Current original", { exact: true }).length)
    .toBe(0);
  await flushSync(() =>
    (window as any).selectEvidence(
      "same",
      "project-new",
      "change-new",
      "hash-final",
    ),
  );
  await expect.poll(() => (window as any).requests.length).toBe(4);
  await flushSync(() =>
    (() => {
      (window as any).requests[2].reject("Stale read failure");
      (window as any).requests[3].resolve("Final original");
    })(),
  );
  await expect
    .element(page.getByText("Final original", { exact: true }))
    .toBeVisible();
  await expect
    .poll(() => page.getByText("Stale read failure", { exact: false }).length)
    .toBe(0);
});
test("full text offers Markdown reading and exact source; empty content stays explicit", async () => {
  await mount();
  await flushSync(() => (window as any).selectEvidence("markdown"));
  await expect.poll(() => (window as any).requests.length).toBe(1);
  await flushSync(() =>
    (window as any).requests[0].resolve("# Recorded title\n**complete**"),
  );
  await expect
    .element(
      page.getByRole("heading", { name: "Recorded title", exact: false }),
    )
    .toBeVisible();
  await page.getByRole("button", { name: "Source", exact: false }).click();
  await expect
    .element(page.getBySelector("pre code"))
    .toMatchTextContent("# Recorded title");
  await flushSync(() => (window as any).selectEvidence("empty"));
  await expect.poll(() => (window as any).requests.length).toBe(2);
  await flushSync(() => (window as any).requests[1].resolve(""));
  await expect
    .element(page.getByText("Evidence is empty", { exact: false }))
    .toBeVisible();
});
test("full reading does not truncate text and preserves code and terminal formatting", async () => {
  await mount();
  await flushSync(() =>
    (window as any).showContent("text", "# heading\n" + "line\n".repeat(24)),
  );
  await expect
    .element(page.getByRole("heading", { name: "heading", exact: true }))
    .toBeVisible();
  await expect
    .element(page.getBySelector(".text-view p"))
    .toHaveTextContent(Array(24).fill("line").join(" "));
  await page.getByRole("button", { name: "Source", exact: true }).click();
  expect(await page.getBySelector("pre code").element().textContent).toBe(
    "# heading\n" + "line\n".repeat(24),
  );
  await expect
    .poll(
      () =>
        page.getByRole("button", { name: "View full data", exact: false })
          .length,
    )
    .toBe(0);
  await flushSync(() =>
    (window as any).showContent("code", "const answer = 42;\n  next();"),
  );
  await expect
    .poll(() =>
      [...document.querySelectorAll(".code-view__text")]
        .map(node => node.textContent)
        .join("\n"),
    )
    .toBe("const answer = 42;\n  next();");
  await flushSync(() =>
    (window as any).showContent("terminal", "$ test\n  passed"),
  );
  await expect
    .poll(
      () =>
        document.querySelectorAll(
          ".evidence-content--terminal .terminal-view .xterm",
        ).length,
    )
    .toBe(1);
  await page.getByRole("button", { name: "Raw output", exact: true }).click();
  await expect
    .element(page.getBySelector(".evidence-content--terminal pre code"))
    .toHaveTextContent("$ test\n  passed", { normalizeWhitespace: false });
});
test("an unreadable image exposes an image retry", async () => {
  await mount();
  await flushSync(() => (window as any).showContent("image", "/missing.png"));
  await expect
    .element(page.getByRole("alert", { exact: false }))
    .toMatchTextContent("Unable to display image");
  await page.getByRole("button", { name: "Retry image", exact: false }).click();
  await expect
    .element(page.getByRole("alert", { exact: false }))
    .toMatchTextContent("Unable to display image");
});
test("full image zoom closes by Escape or button and resets on evidence identity change", async () => {
  await mount();
  await flushSync(() =>
    (window as any).selectEvidence(
      "image",
      "project",
      "change",
      "hash-one",
      "image",
    ),
  );
  await expect.poll(() => (window as any).requests.length).toBe(1);
  await flushSync(() =>
    (window as any).requests[0].resolve(
      "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFgAI/ScLytQAAAABJRU5ErkJggg==",
    ),
  );
  const expand = page.getByRole("button", {
    name: "Expand evidence image",
    exact: false,
  });
  await expect.element(expand).toBeVisible();
  await expand.click();
  await expect
    .element(
      page.getByRole("dialog", {
        name: "Expanded evidence image",
        exact: false,
      }),
    )
    .toBeVisible();
  const zoomClose = page.getByRole("button", {
    name: "Close expanded image",
    exact: false,
  });
  await expect.element(zoomClose).toHaveFocus();
  await userEvent.keyboard("{Tab}");
  await expect.element(zoomClose).toHaveFocus();
  await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  await expect.element(zoomClose).toHaveFocus();
  await userEvent.keyboard("{Escape}");
  await expect
    .poll(
      () =>
        page.getByRole("dialog", {
          name: "Expanded evidence image",
          exact: false,
        }).length,
    )
    .toBe(0);
  await expect.element(expand).toHaveFocus();
  await expand.click();
  await zoomClose.click();
  await expect
    .poll(
      () =>
        page.getByRole("dialog", {
          name: "Expanded evidence image",
          exact: false,
        }).length,
    )
    .toBe(0);
  await expand.click();
  await flushSync(() =>
    (window as any).selectEvidence(
      "image",
      "project",
      "change",
      "hash-two",
      "image",
    ),
  );
  await expect
    .poll(
      () =>
        page.getByRole("dialog", {
          name: "Expanded evidence image",
          exact: false,
        }).length,
    )
    .toBe(0);
  await expect.poll(() => (window as any).requests.length).toBe(2);
});
