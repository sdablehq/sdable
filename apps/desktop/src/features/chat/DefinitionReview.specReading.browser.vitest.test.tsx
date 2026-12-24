import { afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { DefinitionReview } from "./DefinitionReview";
import { definitionReviewSchema, type DefinitionReview as DefinitionReviewData } from "../../lib/definitionReview";
import "../../styles/app.scss";

afterEach(async () => { await cleanup(); });

const scenarios = (from: number, to: number, patch?: { number: number; input: string; result: string }) =>
  Array.from({ length: to - from + 1 }, (_, index) => {
    const number = from + index;
    const input = patch?.number === number ? patch.input : "input " + number;
    const result = patch?.number === number ? patch.result : "result " + number;
    return `#### Scenario: S${number}\n\n- **WHEN** ${input}\n- **THEN** ${result}`;
  }).join("\n\n");

const requirementBody = "The reader SHALL show the fixed Current Spec.";

const delta = `## MODIFIED Requirements

### Requirement: Shared reader

${requirementBody}

${scenarios(1, 8, { number: 8, input: "changed input", result: "changed result" })}
`;

const baseline = `# capability Specification

## Purpose

Read proposals.

## Requirements

### Requirement: Shared reader

${requirementBody}

${scenarios(1, 8)}
`;

const review = (content: string): DefinitionReviewData => ({
  version: 1, locale: "zh-CN", description: "目标",
  documents: { proposal: "提案正文", design: "设计正文", tasks: "任务正文", specs: [{ capability: "capability", content }] },
});

function specTab() {
  return [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(tab => tab.textContent === "Specs")!;
}

async function openSpecs(content = delta, currentSpecs: { capability: string; content: string }[] = [{ capability: "capability", content: baseline }], error?: unknown) {
  await render(<DefinitionReview review={review(content)} locale="zh-CN" currentSpecs={currentSpecs} currentSpecsError={error} />);
  await userEvent.click(specTab());
}

test("one changed Scenario is shown while the other seven remain behind the carried text button", async () => {
  await openSpecs();
  const changed = document.querySelector(".definition-spec-reading__requirement")!;
  expect(changed.querySelectorAll(".definition-spec-reading__scenario h5").length).toBe(1);
  expect(changed.textContent).toContain("场景：S8");
  expect(changed.querySelector('.definition-spec-reading__line[data-change="removed"]')?.textContent).toContain("input 8");
  expect(changed.querySelector('.definition-spec-reading__line[data-change="added"]')?.textContent).toContain("changed input");
  const carried = [...document.querySelectorAll<HTMLButtonElement>(".definition-spec-reading__carried > button")]
    .find(button => button.textContent === "查看沿用的 7 个场景")!;
  expect(carried.getAttribute("aria-expanded")).toBe("false");
  expect(document.body.textContent).not.toContain("场景：S1");
  await userEvent.click(carried);
  expect(carried.getAttribute("aria-expanded")).toBe("true");
  expect(document.body.textContent).toContain("场景：S1");
  await userEvent.click(carried);
  expect(document.body.textContent).not.toContain("场景：S1");
});

test("a Requirement body change is visible and the full proposal text remains switchable", async () => {
  const changedBody = `## MODIFIED Requirements\n\n### Requirement: Shared reader\n\nThe reader MUST show the fixed Current Spec and its diff.\n\n${scenarios(1, 8)}`;
  await openSpecs(changedBody);
  const requirement = document.querySelector(".definition-spec-reading__requirement")!;
  expect(requirement.querySelector('.definition-spec-reading__line[data-change="removed"]')?.textContent).toContain("The reader 必须 show the fixed Current Spec.");
  expect(requirement.querySelector('.definition-spec-reading__line[data-change="added"]')?.textContent).toContain("and its diff");
  expect(requirement.textContent).toContain("查看沿用的 8 个场景");
  const toggle = [...document.querySelectorAll<HTMLButtonElement>(".definition-spec-reading__toolbar button")][0]!;
  expect(toggle.getAttribute("aria-pressed")).toBe("false");
  await userEvent.click(toggle);
  expect(toggle.getAttribute("aria-pressed")).toBe("true");
  expect(document.body.textContent).toContain("查看相对当前 Spec 的差异");
  expect(document.querySelectorAll(".definition-spec-reading__requirement").length).toBe(1);
  expect(document.querySelector(".definition-spec-reading__requirement")?.textContent).toContain("场景：S1");
});

test("a failed fixed Current Spec read keeps the registered proposal text and shows the diagnostic", async () => {
  await openSpecs(delta, [], new Error("Current Spec commit is unavailable"));
  expect(document.body.textContent).toContain("无法读取该方案固定的 Current Spec；以下为已登记的提案原文。");
  expect(document.body.textContent).toContain("Current Spec commit is unavailable");
  expect(document.body.textContent).toContain("场景：S8");
  expect(document.querySelector(".definition-spec-reading__toolbar")).toBeNull();
  expect(document.querySelector(".definition-spec-reading__carried")).toBeNull();
});

test("a new Context declaration shows its path, text, and capabilities under the same version", async () => {
  const declaration = "name: 提案域\nowns: 审阅材料\nboundary: 只读原文\n";
  const review: DefinitionReviewData = {
    version: 1, locale: "zh-CN", description: "目标",
    documents: {
      proposal: "提案正文", design: "设计正文", tasks: "任务正文",
      specs: [{ capability: "initiative-plan/reviews", content: delta }],
      contexts: [{ context: "initiative-plan", content: declaration }],
    },
  };
  await render(<DefinitionReview review={review} locale="zh-CN"
    currentContexts={[{ context: "initiative-plan", content: null }]} />);
  const tab = [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')]
    .find(candidate => candidate.textContent === "Context 声明")!;
  await userEvent.click(tab);
  expect(document.body.textContent).toContain("initiative-plan");
  expect(document.body.textContent).toContain("openspec/specs/initiative-plan/context.yaml");
  expect(document.body.textContent).toContain("本次新增");
  expect(document.querySelector(".definition-context-reading__yaml")?.textContent).toContain("boundary: 只读原文");
  expect(document.body.textContent).toContain("initiative-plan/reviews");
});

test("an unchanged Context declaration is not marked as modified", async () => {
  const declaration = "name: 提案域\nowns: 审阅材料\nboundary: 只读原文\n";
  const review: DefinitionReviewData = {
    version: 1, locale: "zh-CN", description: "目标",
    documents: {
      proposal: "提案正文", design: "设计正文", tasks: "任务正文", specs: [],
      contexts: [{ context: "initiative-plan", content: declaration }],
    },
  };
  await render(<DefinitionReview review={review} locale="zh-CN"
    currentContexts={[{ context: "initiative-plan", content: declaration }]} />);
  const tab = [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')]
    .find(candidate => candidate.textContent === "Context 声明")!;
  await userEvent.click(tab);
  expect(document.body.textContent).not.toContain("本次修改");
  expect(document.body.textContent).not.toContain("本次新增");
});


test("an external workflow reads its submitted files by relative path", async () => {
  const external: DefinitionReviewData = {
    version: 1, locale: "zh-CN", description: "目标",
    documents: {
      proposal: "", design: "", tasks: "", specs: [],
      files: [
        { path: "review.md", content: "## Review\nReview text" },
        { path: "specs/admission/spec.md", content: "## ADDED Requirements\n\n### Requirement: Custom file" },
      ],
    },
  };
  await render(<DefinitionReview review={external} locale="zh-CN" />);
  expect([...document.querySelectorAll('[role="tab"]')].map(node => node.textContent))
    .toEqual(["总览", "描述", "review.md", "specs/admission/spec.md"]);
  expect(document.body.textContent).toContain("Review text");
  expect(document.body.textContent).toContain("Custom file");
  expect(document.querySelector('[role="tab"]')?.textContent).toBe("总览");
  expect(document.querySelector('[role="tab"]')?.getAttribute("aria-selected")).toBe("true");
});

test("external workflow file tabs support keyboard navigation", async () => {
  const external: DefinitionReviewData = {
    version: 1, locale: "zh-CN", description: "目标",
    documents: {
      proposal: "", design: "", tasks: "", specs: [],
      files: [
        { path: "review.md", content: "## Review\nReview text" },
        { path: "specs/admission/spec.md", content: "## ADDED Requirements\n\n### Requirement: Custom file" },
      ],
    },
  };
  await render(<DefinitionReview review={external} locale="zh-CN" />);
  const overview = [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')]
    .find(node => node.textContent === "总览")!;
  overview.focus();
  await userEvent.keyboard("{ArrowRight}");
  expect([...document.querySelectorAll('[role="tab"]')]
    .find(node => node.textContent === "描述")?.getAttribute("aria-selected")).toBe("true");
  await userEvent.keyboard("{ArrowRight}");
  expect([...document.querySelectorAll('[role="tab"]')]
    .find(node => node.textContent === "review.md")?.getAttribute("aria-selected")).toBe("true");
});

test("a confirmed definition shows the selected version and the exact requirement together", async () => {
  const draft = review(delta);
  const references = [{ original: { version: "v21", manifest: "digest" }, requirements: [requirementBody] }];
  const parsed = definitionReviewSchema.parse({ ...draft, documents: { ...draft.documents, references } });
  expect(parsed).not.toHaveProperty("delivery");
  expect(definitionReviewSchema.safeParse({ ...draft, references }).success).toBe(false);
  await render(<DefinitionReview review={parsed} locale="zh-CN" />);
  const scope = document.querySelector(".definition-reference-item");
  expect(scope?.textContent).toContain("v21");
  expect(scope?.textContent).toContain(requirementBody);
  expect(scope?.querySelector("textarea")).toBeNull();
});

test("historical plans show their scope and proposed revision without empty workflow sections", async () => {
  const draft = {
    title: "切换详情", description: "从看板进入详情并返回", locale: "zh-CN", version: 1,
    delivery: { plan: "从看板进入详情并返回", requirements: [
      {key:"open", content:"操作栏随详情退场", scenarios:["打开草稿时隐藏看板搜索"]},
    ], revision:{kind:"proposed",text:"详情打开时隐藏看板操作"} },
  };
  const parsed = definitionReviewSchema.parse(draft);
  expect(definitionReviewSchema.safeParse({...draft,delivery:undefined}).success).toBe(false);
  expect(definitionReviewSchema.parse({...draft,documents:{proposal:"",specs:[],design:"",tasks:""}})).toEqual(parsed);
  await render(<DefinitionReview review={parsed} locale="zh-CN" />);
  expect(document.body.textContent).toContain("操作栏随详情退场");
  expect(document.body.textContent).toContain("打开草稿时隐藏看板搜索");
  expect(document.querySelector(".definition-reference-scope textarea")?.textContent).toBe("详情打开时隐藏看板操作");
  expect(document.querySelectorAll('[role="tab"]').length).toBe(2);
});
