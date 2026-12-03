import { beforeEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { flushSync } from "react-dom";
import { render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "../../../apps/desktop/src/features/chat/AssistantThread";
import { DefinitionReview } from "../../../apps/desktop/src/features/chat/DefinitionReview";
import { ChangeOpenSpec } from "../../../apps/desktop/src/features/projects/ChangeOpenSpec";
import { MarkdownView } from "../../../apps/desktop/src/components/ui/MarkdownView";
import { locales } from "../../../apps/desktop/src/i18n/locales";
import type { SessionEvent } from "../../../apps/desktop/src/types/session";
import { assistantThreadFixtureProps } from "../../fixtures/data/assistant-thread";
import { agentTurnFixture } from "../../fixtures/data/domain-data";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
const initialMarkdown = [
  "## Tasks",
  "",
  "- [ ] 1.1 " + "确认任务正文在窄窗口中换行后仍然完整可读。".repeat(12),
  "- [x] 1.2 已完成",
  "- 普通项目",
  "- [ ] 1.3 父任务",
  "  - [x] 1.3.1 子任务",
  "  - 子级普通项目",
  "",
  "## 多段任务",
  "",
  "- [ ] 多段任务 " + "后续文字应与第一行正文对齐。".repeat(16),
  "",
  "  第二段任务说明。",
  "",
  "  ```text",
  "  - [ ] 代码中的任务语法",
  "  ```",
  "",
  "## 编号",
  "",
  "1. 普通第一项",
  "2. 普通第二项",
].join("\n");
const surfaces = ["Chat", "Review", "Detail"] as const;
const turn = agentTurnFixture({
  id: "turn",
  sessionId: "session",
  eventId: "answer",
  phase: "terminal",
  outcome: "completed",
  status: "completed",
  startedAtMs: 1000,
  finishedAtMs: 2000,
});

let container: HTMLDivElement;
let setTasks: (value: string) => void;
let source: string;
const hostCalls: string[] = [];
function TaskSurfaces() {
  const [value, setValue] = useState(initialMarkdown);
  source = value;
  setTasks = setValue;
  const documents = {
    proposal: "Proposal",
    specs: [],
    design: "Design",
    tasks: value,
  };
  const events: SessionEvent[] = [
    {
      eventId: "answer",
      sequence: 1,
      kind: "assistantMessage",
      content: value,
      parts: [
        {
          id: "text",
          kind: "text",
          text: value,
          messagePhase: "finalAnswer",
          status: "complete",
          toolName: null,
          arguments: null,
          argumentsTruncated: false,
          result: null,
          resultTruncated: false,
          actionExecutionId: null,
        },
      ],
    },
  ];
  return (
    <main style={{ maxWidth: 960, margin: "auto", padding: 16, minWidth: 0 }}>
      <section aria-label="Chat">
        <h2>Chat</h2>
        <AssistantThread
          {...assistantThreadFixtureProps({
            readOnly: true,
            events,
            turn,
            turns: [turn],
            isRunning: false,
          })}
        />
      </section>
      <section aria-label="Review">
        <h2>Review</h2>
        <DefinitionReview
          locale="zh-CN"
          review={{
            version: 1,
            locale: "zh-CN",
            description: "任务阅读",
            documents,
          }}
        />
      </section>
      <section aria-label="Detail">
        <h2>Detail</h2>
        <ChangeOpenSpec
          documents={documents}
          current
          locale="zh-CN"
          t={locales["zh-CN"]}
          specs={null}
        />
      </section>
      <section aria-label="Embedded" className="detail-section">
        <h2>Embedded</h2>
        <MarkdownView content={value} />
      </section>
    </main>
  );
}
beforeEach(() => {
  hostCalls.length = 0;
  mockIPC((command) => {
    hostCalls.push(command);
  });
  container = document.body.appendChild(document.createElement("div"));

});
beforeEach(() => () => {
  document.documentElement.removeAttribute("data-theme");
  document.documentElement.style.removeProperty("--font-size-scale-ui");
});
async function openTasks() {
  const view = await renderReact(<TaskSurfaces />, { container: container! });
  for (const name of ["Review", "Detail"]) {
    await page
      .getByRole("region", { name, exact: true })
      .getByRole("tab", { name: "Tasks", exact: true })
      .click();
  }
  return view;
}
function region(name: string) {
  return page.getByRole("region", { name, exact: true });
}
function expectWrappedAlignment(element: Element) {
  const body = element.querySelector(":scope > p") ?? element;
  const text = [...body.childNodes].find(
    (node) =>
      node.nodeType === Node.TEXT_NODE &&
      (node.textContent?.trim().length ?? 0) > 30,
  )!;
  const range = document.createRange();
  range.setStart(text, text.textContent!.search(/\S/));
  range.setEnd(text, text.textContent!.length);
  const lines = [...range.getClientRects()].filter((rect) => rect.width > 0);
  expect(lines.length).toBeGreaterThan(1);
  for (const line of lines)
    expect(Math.abs(line.x - lines[0]!.x)).toBeLessThanOrEqual(1);
  expect(
    lines[0]!.x - element.querySelector("input")!.getBoundingClientRect().right,
  ).toBeGreaterThanOrEqual(3);
}
test.each(["light", "dark"])("task markers in %s mode", async mode => {
  await page.viewport(960, 800);
  await openTasks();
  document.documentElement.dataset.theme = mode;
  document.documentElement.style.setProperty(
    "--font-size-scale-ui",
    "14px",
  );
  for (const name of [...surfaces, "Embedded"]) {
    const surface = region(name);
    const items = surface.element().querySelectorAll("li.task-list-item");
    expect(items).toHaveLength(5);
    const inputs = surface
      .element()
      .querySelectorAll<HTMLInputElement>('input[type="checkbox"]');
    expect(inputs).toHaveLength(5);
    for (const [index, checked] of [
      false,
      true,
      false,
      true,
      false,
    ].entries()) {
      expect(inputs[index]).toBeDisabled();
      expect(inputs[index]!.checked).toBe(checked);
      expect(getComputedStyle(items[index]!).listStyleType).toBe("none");
      const box = inputs[index]!.getBoundingClientRect();
      expect(box.width).toBeGreaterThan(8);
      expect(box.width).toBeLessThanOrEqual(
        parseFloat(
          getComputedStyle(inputs[index]!.parentElement!).fontSize,
        ) + 1,
      );
      expect(Math.abs(box.width - box.height)).toBeLessThanOrEqual(1);
    }
    expectWrappedAlignment(items[0]!);
    expectWrappedAlignment(items[items.length - 1]!);
    const topItems = [...items].filter(
      (item) => !item.parentElement!.closest("li"),
    );
    expect(topItems.length).toBeGreaterThan(0);
    for (const item of topItems) {
      const offset =
        item.querySelector("input")!.getBoundingClientRect().x -
        item.closest(".markdown-content")!.getBoundingClientRect().x;
      expect(Math.abs(offset)).toBeLessThanOrEqual(1);
    }
    await expect
      .element(surface.getByText("第二段任务说明。", { exact: true }))
      .toBeVisible();
  }
});
test("mixed and nested lists retain markers and literal code", async () => {
  await openTasks();
  for (const name of surfaces) {
    const surface = region(name);
    for (const label of ["普通项目", "子级普通项目"]) {
      expect(
        getComputedStyle(
          surface.getByText(label, { exact: true }).element().closest("li")!,
        ).listStyleType,
      ).toMatch(/^(disc|circle|square)$/);
    }
    for (const label of ["普通第一项", "普通第二项"]) {
      expect(
        getComputedStyle(
          surface.getByText(label, { exact: true }).element().closest("li")!,
        ).listStyleType,
      ).toBe("decimal");
    }
    expect(
      surface
        .element()
        .querySelectorAll("li.task-list-item > ul > li.task-list-item"),
    ).toHaveLength(1);
    const parent = surface
      .element()
      .querySelector("li.task-list-item:has(> ul > li.task-list-item)")!;
    expect(
      parent.querySelector(":scope > ul input")!.getBoundingClientRect().x,
    ).toBeGreaterThan(
      parent.querySelector(":scope > input")!.getBoundingClientRect().x,
    );
    expect(surface.element().querySelector("pre code")!.textContent).toBe(
      "- [ ] 代码中的任务语法\n",
    );
    expect(surface.element().querySelectorAll("pre input")).toHaveLength(0);
    await expect
      .element(surface.getByText("1.2 已完成", { exact: true }))
      .toBeVisible();
  }
});
test("task state follows source across clicks, tabs, updates and reopening", async () => {
  const view = await openTasks();
  for (const name of surfaces) {
    const input = region(name)
      .element()
      .querySelector<HTMLInputElement>("input")!;
    await userEvent.click(input, { force: true });
    expect(input).not.toBeChecked();
  }
  expect(source).toBe(initialMarkdown);
  flushSync(() => setTasks(initialMarkdown.replace("- [ ] 1.1", "- [x] 1.1")));
  for (const name of surfaces)
    await expect
      .element(region(name).getByRole("checkbox").first())
      .toBeChecked();
  const detail = region("Detail");
  await detail.getByRole("tab", { name: "Proposal", exact: true }).click();
  await detail.getByRole("tab", { name: "Tasks", exact: true }).click();
  expect(detail.element().querySelector("input")).toBeChecked();
  flushSync(() => setTasks(initialMarkdown));
  for (const name of surfaces)
    await expect
      .element(region(name).getByRole("checkbox").first())
      .not.toBeChecked();
  expect(hostCalls).toEqual([]);
  await view.unmount();
  view.container.remove();
  container = document.body.appendChild(document.createElement("div"));
  await openTasks();
  for (const name of surfaces)
    await expect
      .element(region(name).getByRole("checkbox").first())
      .not.toBeChecked();
});
