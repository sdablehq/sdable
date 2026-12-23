import { afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { DefinitionReview } from "../chat/DefinitionReview";
import type { DefinitionReview as DefinitionReviewData } from "../../lib/definitionReview";
import { DefinitionRevisionContent } from "./DefinitionRevisionContent";
import type { DefinitionRevisionProposal } from "../../types/agentInteraction";
import type { DefinitionDocuments } from "../../types/change";
import "../../styles/app.scss";

afterEach(async () => { await cleanup(); });

const overviewReview: DefinitionReviewData = {
  version: 1,
  locale: "zh-CN",
  description: "总览中的说明正文。\n\n### 正文标题\n\n说明的第二段。",
  documents: {
    proposal: "总览中的提案正文。",
    specs: [],
    design: "总览中的设计正文。",
    tasks: "- 总览中的任务",
  },
};

test("总览宽窗把章节名放在正文外侧，窄窗移到段前并与 Markdown 标题区分", async () => {
  const host = document.body.appendChild(document.createElement("div"));
  host.style.width = "900px";
  await render(<DefinitionReview review={overviewReview} locale="zh-CN" hideTitle hideStatus />, { container: host });
  const documentRoot = host.querySelector<HTMLElement>(".definition-review__document")!;
  expect(documentRoot).not.toBeNull();
  const sections = [...host.querySelectorAll<HTMLElement>(".definition-review__section[data-overview]")];
  const description = sections.find(section => section.textContent?.includes("总览中的说明正文"))!;
  const title = description.querySelector<HTMLElement>(".definition-review__section-title")!;
  const body = description.querySelector<HTMLElement>(".definition-review__section-body")!;
  const markdownHeading = body.querySelector<HTMLElement>("h3")!;
  const wideTitle = title.getBoundingClientRect();
  const wideBody = body.getBoundingClientRect();
  expect(wideTitle.right).toBeLessThanOrEqual(wideBody.left + 1);
  expect(wideBody.left).toBeGreaterThan(description.getBoundingClientRect().left);
  expect(parseFloat(getComputedStyle(title).fontSize)).toBeLessThan(parseFloat(getComputedStyle(markdownHeading).fontSize));
  expect(getComputedStyle(title).color).not.toBe(getComputedStyle(markdownHeading).color);

  const overviewParagraph = body.querySelector("p")!;
  const overviewFontSize = getComputedStyle(overviewParagraph).fontSize;
  const overviewLineHeight = getComputedStyle(overviewParagraph).lineHeight;

  host.style.width = "480px";
  await new Promise(requestAnimationFrame);
  const narrowTitle = title.getBoundingClientRect();
  const narrowBody = body.getBoundingClientRect();
  expect(narrowTitle.bottom).toBeLessThanOrEqual(narrowBody.top + 2);
  expect(Math.abs(narrowTitle.left - narrowBody.left)).toBeLessThanOrEqual(1);

  await userEvent.click([...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(tab => tab.textContent === "Proposal")!);
  const pageParagraph = host.querySelector<HTMLElement>(".definition-review__section-body p")!;
  expect(getComputedStyle(pageParagraph).fontSize).toBe(overviewFontSize);
  expect(getComputedStyle(pageParagraph).lineHeight).toBe(overviewLineHeight);
  host.remove();
});

const previousDocuments: DefinitionDocuments = {
  proposal: "## Why\n\nFirst paragraph.\n\nSecond old.\n\nThird.\n\nFourth.\n\nFifth.\n\nSixth.\n\nSeventh.\n\nEighth.",
  specs: [{ capability: "reader", content: "## Requirements\n\n### Requirement: Reading\n\nOld body.\n\n#### Scenario: Read\n\n- **WHEN** old input\n- **THEN** old result" }],
  design: "## Design\n\nSame design.",
  tasks: "- [ ] Same task",
};
const documents: DefinitionDocuments = {
  ...previousDocuments,
  proposal: "## Why\n\nFirst paragraph.\n\nSecond new.\n\nThird.\n\nFourth.\n\nFifth.\n\nSixth.\n\nSeventh.\n\nEighth.",
  specs: [{ capability: "reader", content: "## MODIFIED Requirements\n\n### Requirement: Reading\n\nNew body.\n\n#### Scenario: Read\n\n- **WHEN** new input\n- **THEN** old result" }],
};
const revision: DefinitionRevisionProposal = {
  title: "Same title",
  description: "## Why\n\nFirst paragraph.\n\nSecond old.\n\nThird.",
  documents,
  actionable: true,
  unavailableReason: null,
  review: {
    previousTitle: "Same title",
    previousDescription: "## Why\n\nFirst paragraph.\n\nSecond old.\n\nThird.",
    previousDocuments,
    impact: { titleChanged: false, descriptionChanged: true, documentsChanged: true, definitionChanged: true },
  },
};

test("修订文档逐行显示行号与增删符号，变化位置以文字标记而不是整块底色", async () => {
  const host = document.body.appendChild(document.createElement("div"));
  host.style.width = "900px";
  await render(<DefinitionRevisionContent proposal={revision} locale="zh-CN" hideTitle />, { container: host });
  await userEvent.click([...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(tab => tab.textContent === "Proposal")!);
  const removed = host.querySelector<HTMLElement>('.definition-comparison__cell[data-change="removed"]')!;
  const added = host.querySelector<HTMLElement>('.definition-comparison__cell[data-change="added"]')!;
  expect(removed.querySelector(".definition-comparison__line-number")?.textContent).toBe("5");
  expect(added.querySelector(".definition-comparison__line-number")?.textContent).toBe("5");
  expect(removed.querySelector(".definition-comparison__marker")?.textContent).toBe("−");
  expect(added.querySelector(".definition-comparison__marker")?.textContent).toBe("+");
  expect(removed.querySelector("mark.definition-comparison__change")?.textContent).toBe("old");
  expect(added.querySelector("mark.definition-comparison__change")?.textContent).toBe("new");
  expect(getComputedStyle(removed).backgroundColor).toBe("rgba(0, 0, 0, 0)");
  expect(getComputedStyle(added).backgroundColor).toBe("rgba(0, 0, 0, 0)");
  const row = removed.closest<HTMLElement>(".definition-comparison__row")!;
  expect(getComputedStyle(row).backgroundColor).toBe("rgba(0, 0, 0, 0)");
  expect(getComputedStyle(added).display).not.toBe("none");
  expect(added.getBoundingClientRect().top).toBeGreaterThanOrEqual(removed.getBoundingClientRect().bottom - 1);
  const sameProposed = host.querySelector<HTMLElement>('.definition-comparison__row[data-change="same"] .definition-comparison__cell--proposed')!;
  expect(getComputedStyle(sameProposed).display).toBe("none");
  expect(removed.querySelector(".definition-comparison__line-number--companion")).toBeNull();

  const unchanged = host.querySelector<HTMLDetailsElement>(".definition-comparison__context")!;
  expect(unchanged.hasAttribute("open")).toBe(false);
  expect(unchanged.textContent).toContain("未改动的内容");
  await userEvent.click(unchanged.querySelector("summary")!);
  expect(unchanged.open).toBe(true);

  await userEvent.click([...host.querySelectorAll<HTMLButtonElement>('button')].find(button => button.textContent === "双栏")!);
  const splitRemoved = host.querySelector<HTMLElement>('.definition-comparison__cell[data-change="removed"]')!;
  const splitAdded = host.querySelector<HTMLElement>('.definition-comparison__cell[data-change="added"]')!;
  expect(splitRemoved.querySelector(".definition-comparison__line-number")?.textContent).toBe("5");
  expect(splitAdded.querySelector(".definition-comparison__line-number")?.textContent).toBe("5");
  expect(Math.abs(splitRemoved.getBoundingClientRect().top - splitAdded.getBoundingClientRect().top)).toBeLessThanOrEqual(1);
  host.style.width = "500px";
  await new Promise(requestAnimationFrame);
  expect(splitRemoved.getBoundingClientRect().left).toBe(splitAdded.getBoundingClientRect().left);
  expect(splitAdded.getBoundingClientRect().top).toBeGreaterThanOrEqual(splitRemoved.getBoundingClientRect().bottom - 1);
  host.remove();
});

test("修订的需求页逐行显示行号并保留增删符号", async () => {
  const host = document.body.appendChild(document.createElement("div"));
  host.style.width = "900px";
  await render(<DefinitionRevisionContent proposal={revision} locale="zh-CN" hideTitle />, { container: host });
  await userEvent.click([...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(tab => tab.textContent === "Specs")!);
  const removed = [...host.querySelectorAll<HTMLElement>('.definition-spec-reading__line[data-change="removed"]')];
  const added = [...host.querySelectorAll<HTMLElement>('.definition-spec-reading__line[data-change="added"]')];
  expect(removed.length).toBeGreaterThan(0);
  expect(added.length).toBeGreaterThan(0);
  expect(removed.every(line => line.querySelector(".definition-spec-reading__line-number")?.textContent?.trim())).toBe(true);
  expect(added.every(line => line.querySelector(".definition-spec-reading__line-number")?.textContent?.trim())).toBe(true);
  expect(removed.some(line => line.querySelector(".definition-spec-reading__marker")?.textContent === "−")).toBe(true);
  expect(added.some(line => line.querySelector(".definition-spec-reading__marker")?.textContent === "+")).toBe(true);
  expect(removed.some(line => line.textContent?.includes("Old body."))).toBe(true);
  expect(added.some(line => line.textContent?.includes("New body."))).toBe(true);
  expect(removed.every(line => getComputedStyle(line).backgroundColor === "rgba(0, 0, 0, 0)")).toBe(true);
  expect(added.every(line => getComputedStyle(line).backgroundColor === "rgba(0, 0, 0, 0)")).toBe(true);
  const whenAdded = added.find(line => line.textContent?.includes("new input"))!;
  expect(whenAdded.querySelector(".definition-spec-reading__line-number")?.textContent).toBe("9");
  host.remove();
});


test("代码块在修订和需求差异中保持原文与逐行上下文，不被投影或任务勾选改写", async () => {
  const previous = "First \u{1F600} tail.\n\n```ts\nconst WHEN = 1;\n- [ ] example\n```";
  const proposed = "First \u{1F601} tail.\n\n```ts\nconst WHEN = 1;\n- [ ] example\n```";
  const codeRevision: DefinitionRevisionProposal = {
    ...revision,
    description: proposed,
    review: {
      ...revision.review!,
      previousDescription: previous,
      impact: { ...revision.review!.impact, descriptionChanged: true },
    },
  };
  const host = document.body.appendChild(document.createElement("div"));
  host.style.width = "900px";
  await render(<DefinitionRevisionContent proposal={codeRevision} locale="zh-CN" hideTitle />, { container: host });
  await userEvent.click([...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(tab => tab.textContent === "描述")!);
  const comparison = host.querySelector<HTMLElement>(".definition-comparison__grid")!;
  expect(comparison.textContent).toContain("const WHEN = 1;");
  expect(comparison.textContent).not.toContain("const 当 = 1;");
  expect(comparison.textContent).toContain("- [ ] example");
  expect(comparison.querySelector('input[type="checkbox"]')).toBeNull();
  expect(comparison.textContent).not.toContain("\uFFFD");
  expect([...comparison.querySelectorAll("mark.definition-comparison__change")].map(node => node.textContent))
    .toEqual(["😀", "😁"]);

  const currentSpec = "## Requirements\n\n### Requirement: Reading\n\nOld body.\n\n```ts\nconst WHEN = 1;\n```";
  const deltaSpec = "## MODIFIED Requirements\n\n### Requirement: Reading\n\nNew body.\n\n```ts\nconst WHEN = 1;\n```";
  const review: DefinitionReviewData = {
    version: 1, locale: "zh-CN", description: "说明",
    documents: { proposal: "提案", specs: [{ capability: "reader", content: deltaSpec }], design: "设计", tasks: "- 任务" },
  };
  const specHost = document.body.appendChild(document.createElement("div"));
  specHost.style.width = "900px";
  await render(<DefinitionReview review={review} locale="zh-CN" currentSpecs={[{ capability: "reader", content: currentSpec }]} />, { container: specHost });
  await userEvent.click([...specHost.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(tab => tab.textContent === "Specs")!);
  expect(specHost.querySelector(".definition-spec-reading")?.textContent).toContain("const WHEN = 1;");
  expect(specHost.querySelector(".definition-spec-reading")?.textContent).not.toContain("const 当 = 1;");
  host.remove();
  specHost.remove();
});


test("列表与引用内代码块在修订和需求差异中保持原文且不渲染任务复选框", async () => {
  const previous = "First old.\n\n- item\n\n  ```ts\n  const WHEN = 1;\n  - [ ] list example\n  ```\n\n> quote\n>\n> ```ts\n> const MUST = 2;\n> - [ ] quote example\n> ```";
  const proposed = previous.replace("First old.", "First new.");
  const codeRevision: DefinitionRevisionProposal = {
    ...revision,
    description: proposed,
    review: {
      ...revision.review!,
      previousDescription: previous,
      impact: { ...revision.review!.impact, descriptionChanged: true },
    },
  };
  const host = document.body.appendChild(document.createElement("div"));
  host.style.width = "900px";
  await render(<DefinitionRevisionContent proposal={codeRevision} locale="zh-CN" hideTitle />, { container: host });
  await userEvent.click([...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(tab => tab.textContent === "描述")!);
  const comparison = host.querySelector<HTMLElement>(".definition-comparison__grid")!;
  for (const text of ["const WHEN = 1;", "const MUST = 2;", "- [ ] list example", "- [ ] quote example"]) {
    expect(comparison.textContent).toContain(text);
  }
  expect(comparison.textContent).not.toContain("const 当 = 1;");
  expect(comparison.textContent).not.toContain("const 必须 = 2;");
  expect(comparison.querySelector('input[type="checkbox"]')).toBeNull();

  const currentSpec = "## Requirements\n\n### Requirement: Reading\n\nOld body.\n\n- item\n\n  ```ts\n  const WHEN = 1;\n  - [ ] list example\n  ```\n\n> quote\n>\n> ```ts\n> const MUST = 2;\n> - [ ] quote example\n> ```";
  const deltaSpec = currentSpec.replace("## Requirements", "## MODIFIED Requirements").replace("Old body.", "New body.");
  const review: DefinitionReviewData = {
    version: 1, locale: "zh-CN", description: "说明",
    documents: { proposal: "提案", specs: [{ capability: "reader", content: deltaSpec }], design: "设计", tasks: "- 任务" },
  };
  const specHost = document.body.appendChild(document.createElement("div"));
  specHost.style.width = "900px";
  await render(<DefinitionReview review={review} locale="zh-CN" currentSpecs={[{ capability: "reader", content: currentSpec }]} />, { container: specHost });
  await userEvent.click([...specHost.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(tab => tab.textContent === "Specs")!);
  const specReading = specHost.querySelector<HTMLElement>(".definition-spec-reading")!;
  for (const text of ["const WHEN = 1;", "const MUST = 2;", "- [ ] list example", "- [ ] quote example"]) {
    expect(specReading.textContent).toContain(text);
  }
  expect(specReading.textContent).not.toContain("const 当 = 1;");
  expect(specReading.textContent).not.toContain("const 必须 = 2;");
  host.remove();
  specHost.remove();
});
