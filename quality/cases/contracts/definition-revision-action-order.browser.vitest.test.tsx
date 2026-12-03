import { beforeEach, afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";
import { render as renderReact } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments } from "../../fixtures/tauri/browser-ipc.ts";
import { changeFixture } from "../../fixtures/data/domain-data.ts";
import { DefinitionRevisionPanel } from "../../../apps/desktop/src/features/projects/DefinitionRevisionPanel.tsx";
import { projectScopes } from "../../../apps/desktop/src/lib/desktop.ts";
import { locales, type Locale } from "../../../apps/desktop/src/i18n/locales.ts";
import type { Change } from "../../../apps/desktop/src/types/change.ts";
import type { AgentInteractionRequest } from "../../../apps/desktop/src/types/agentInteraction.ts";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/button-surfaces.scss";


let host: HTMLDivElement | undefined;
let savedLocale: string | null;
const pendingCommands = new Set<ReturnType<typeof deferred>>();
const unchangedContext = "\n\n## Appendix\n\n" + Array.from({ length: 6 }, (_, index) => "原样保留的上下文 " + (index + 1)).join("\n\n");
const documents = {
  proposal: "## Why\n原提案理由\n\n## What Changes\n- 精确提案的变更\n\n## Impact\n精确提案的影响" + unchangedContext,
  design: "原提案设计", tasks: "- [ ] 原提案任务",
  specs: [{ capability: "exact-proposal", content: "## MODIFIED Requirements\n### Requirement: 原提案要求\nThe system SHALL retain the original proposal.\n\n#### Scenario: 原提案场景\n- **WHEN** Human reads\n- **THEN** retain the original" }],
};
afterEach(() => {
  for (const command of pendingCommands) command.resolve(null);
});
beforeEach(() => () => {
  pendingCommands.clear();
  host = undefined;
  if (savedLocale == null) localStorage.removeItem("sdable.locale");
  else localStorage.setItem("sdable.locale", savedLocale);
});

function deferred() {
  let resolve!: (value: unknown) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<unknown>((done, fail) => { resolve = done; reject = fail; });
  return { promise, resolve, reject };
}
function element<T extends HTMLElement = HTMLElement>(selector: string): T {
  const node = host?.querySelector<T>(selector);
  if (!node) throw new Error(`Missing rendered element: ${selector}`);
  return node;
}
function revisionTab(label: string) {
  const tab = [...element('[aria-label="方案修订审阅"], [aria-label="Revision review"]').querySelectorAll<HTMLButtonElement>('[role="tab"]')]
    .find(item => item.textContent === label);
  if (!tab) throw new Error("Missing revision tab: " + label);
  return tab;
}
function revisionPanel() { return element('.definition-revision-content [role="tabpanel"]'); }
const tabLabels = {
  "zh-CN": { overview: "总览", description: "描述", proposal: "Proposal", specs: "Specs", design: "Design", tasks: "Tasks" },
  "en-US": { overview: "Overview", description: "Description", proposal: "Proposal", specs: "Specs", design: "Design", tasks: "Tasks" },
} as const;
function tab(locale: Locale, id: keyof typeof tabLabels["zh-CN"]) { return revisionTab(tabLabels[locale][id]); }
async function readRevisionDocuments(locale: Locale) {
  await userEvent.click(tab(locale, "proposal"));
  expect(tab(locale, "proposal").getAttribute("aria-selected")).toBe("true");
  for (const text of ["原提案理由", "先前理由", "精确提案的变更", "先前变更"]) expect(revisionPanel().textContent).toContain(text);
  await userEvent.click(tab(locale, "design"));
  expect(revisionPanel().textContent).toContain(locale === "zh-CN" ? "本次未修改" : "No changes in this revision.");
  await userEvent.click(tab(locale, "specs"));
  for (const text of ["原提案要求", "原提案场景", "先前要求", "旧要求"]) expect(revisionPanel().textContent).toContain(text);
  await userEvent.click(tab(locale, "tasks"));
  for (const text of ["原提案任务", "先前任务"]) expect(revisionPanel().textContent).toContain(text);
}
async function tabThrough(nodes: HTMLElement[]) {
  nodes[0]!.focus();
  expect(document.activeElement).toBe(nodes[0]);
  for (const node of nodes.slice(1)) {
    await userEvent.tab();
    expect(document.activeElement).toBe(node);
  }
  for (const node of nodes.slice(0, -1).reverse()) {
    await userEvent.tab({ shift: true });
    expect(document.activeElement).toBe(node);
  }
}

type Eligibility = "actionable" | "unavailable" | "processed" | "wrongRevision" | "readError";
async function mount(stage: "Running" | "Ready", locale: Locale, options: {
  approved?: boolean; eligibility?: Eligibility; mode?: "edit" | "confirm"; previous?: boolean;
} = {}) {
  savedLocale = localStorage.getItem("sdable.locale");
  localStorage.setItem("sdable.locale", locale);
  const t = locales[locale];
  const identity = crypto.randomUUID();
  const change = changeFixture({ projectId: `revision-project:${identity}`, id: `revision-change:${identity}`,
    stage, revision: 12, description: "当前描述",
    definitionRevision: { revision: 17, baseFrozenRevision: 8,
      approved: options.approved ?? false, proposal: { description: "提议描述", documents } } });
  const eligibility = options.eligibility ?? "actionable";
  const request: AgentInteractionRequest = {
    projectId: change.projectId, requestId: `interaction:${identity}`, sessionId: `session:${identity}`,
    turnId: `turn:${identity}`, revision: 3, presentation: "blocker", processed: eligibility === "processed",
    payload: { kind: "definitionRevision", arguments: {
      proposalRevision: eligibility === "wrongRevision" ? 16 : 17,
      proposalFingerprint: "proposal-basis", submissionFingerprint: "submission-basis",
    } },
    definitionProposal: { description: "提议描述", documents, stage, actionable: eligibility !== "unavailable",
      ...(options.previous ? { title: "修订标题", review: {
        previousTitle: "先前标题", previousDescription: change.description,
        previousDocuments: {
          proposal: "## Why\n先前理由\n\n## What Changes\n- 先前变更\n\n## Impact\n先前影响" + unchangedContext,
          design: documents.design, tasks: "- [ ] 先前任务",
          specs: [
            { capability: "exact-proposal", content: "## MODIFIED Requirements\n### Requirement: 先前要求\nThe system SHALL retain the previous.\n\n#### Scenario: 先前场景\n- **WHEN** Human reads\n- **THEN** retain" },
            { capability: "old-capability", content: "### Requirement: 旧要求" },
          ],
        },
        impact: { titleChanged: true, descriptionChanged: true, documentsChanged: true, definitionChanged: true },
      } } : {}),
      unavailableReason: eligibility === "unavailable" ? "受控提案不可确认" : null },
  };
  const scope = projectScopes.scope(change.projectId);
  const reads: Record<string, unknown>[] = [];
  const processCalls: Record<string, unknown>[] = [];
  const commands: { args: Record<string, unknown>; response: ReturnType<typeof deferred> }[] = [];
  mockIPC((command, payload) => {
    const args = ipcArguments(payload);
    if (command === "read_definition_revision") {
      reads.push(args);
      if (eligibility === "readError") throw new Error("受控精确提案读取失败");
      return { proposal: request.definitionProposal, fingerprint: "proposal-basis", decision: null, status: "unconfirmed" };
    }
    if (command === "process_session_interaction") {
      processCalls.push(args);
      return { processed: true, sourceSessionId: request.sessionId, event: null, continuation: null };
    }
    if (command === "revise_running_definition") {
      const response = deferred();
      pendingCommands.add(response);
      commands.push({ args, response });
      return response.promise;
    }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));

  async function draw(width = 740, next: Change = change) {
    host!.style.width = `${width}px`;
    host!.style.maxWidth = "100%";
    (await renderReact(<>
      <button data-before>起点</button>
      <DefinitionRevisionPanel change={next} locale={locale} t={t} mode={options.mode ?? "confirm"} recoveryOnly={options.approved ?? false} />
      <button data-after>终点</button>
    </>, { container: host! }));
  }
  await draw();
  return { change, scope, reads, commands, processCalls, requestId: request.requestId, draw, t,
    operation: () => scope.store.getState().sessions.definitionRevisions[change.id] };
}

const scenes = (["Running", "Ready"] as const).flatMap(stage =>
  (["zh-CN", "en-US"] as const).map(locale => ({ stage, locale })));

test.each(["zh-CN", "en-US"] as const)("%s：修订页签只切换阅读区域", async locale => {
  const harness = await mount("Ready", locale, { previous: true });
  await expect.poll(() => host?.querySelector('.definition-revision-content [role="tab"]')).toBeTruthy();
  const overview = tab(locale, "overview");
  const description = tab(locale, "description");
  expect(overview.getAttribute("aria-selected")).toBe("true");
  expect(revisionPanel().textContent).toContain("原提案理由");
  expect(revisionPanel().textContent).not.toContain("提议描述");
  expect(element(".definition-revision-content__tabs").querySelectorAll("[role=tab]")).toHaveLength(6);
  overview.focus();
  await userEvent.keyboard("{ArrowRight}");
  expect(document.activeElement).toBe(description);
  expect(description.getAttribute("aria-selected")).toBe("true");
  expect(revisionPanel().textContent).toContain("提议描述");
  await readRevisionDocuments(locale);
  expect(harness.reads.length).toBeGreaterThan(0);
  expect(harness.processCalls).toHaveLength(0);
});

test("历史修订保留已知文档和不可确认原因", async () => {
  const harness = await mount("Ready", "zh-CN", { eligibility: "unavailable" });
  await expect.poll(() => host?.querySelector('.definition-revision-content [role="tab"]')).toBeTruthy();
  expect(revisionPanel().textContent).toContain("原提案理由");
  await userEvent.click(tab("zh-CN", "description"));
  expect(revisionPanel().textContent).toContain("提议描述");
  expect(revisionPanel().querySelector(".definition-comparison__marker")).toBeNull();
  expect(element(".definition-revision-content").textContent).toContain("受控提案不可确认");
  const approve = [...host!.querySelectorAll("button")].find(button => button.textContent === "确认采纳")!;
  expect(approve.disabled).toBe(true);
  expect(harness.processCalls).toHaveLength(0);
});

test("切换对照布局保留展开的上下文，修订文档页可区分增删", async () => {
  await mount("Ready", "zh-CN", { previous: true });
  await expect.poll(() => host?.querySelector('.definition-revision-content [role="tab"]')).toBeTruthy();
  expect(revisionPanel().textContent).toContain("先前标题");
  expect(revisionPanel().textContent).toContain("修订标题");
  await userEvent.click(tab("zh-CN", "proposal"));
  const comparison = element(".definition-comparison");
  const context = element<HTMLDetailsElement>(".definition-comparison__context");
  expect(context.open).toBe(false);
  const contextSummary = context.querySelector("summary")!;
  contextSummary.focus();
  await userEvent.keyboard("{Enter}");
  expect(context.open).toBe(true);
  const split = [...element(".definition-revision-content__layout").querySelectorAll("button")].find(button => button.textContent === "双栏")!;
  await userEvent.click(split);
  expect(split.getAttribute("aria-pressed")).toBe("true");
  expect(context.open).toBe(true);
  const markers = [...comparison.querySelectorAll<HTMLElement>(".definition-comparison__marker")].map(node => node.textContent);
  expect(markers).toContain("−");
  expect(markers).toContain("+");
  expect(comparison.textContent).toContain("删除的内容");
  expect(comparison.textContent).toContain("新增的内容");

  await userEvent.click(tab("zh-CN", "design"));
  expect(revisionPanel().textContent).toContain("本次未修改");
  expect(revisionPanel().querySelector(".definition-comparison")).toBeNull();

  await userEvent.click(tab("zh-CN", "specs"));
  expect(revisionPanel().textContent).toContain("exact-proposal");
  expect(revisionPanel().textContent).toContain("原提案场景");
  const withdrawn = [...revisionPanel().querySelectorAll<HTMLElement>('.definition-spec-reading__requirement[data-operation="removed"]')]
    .map(node => node.textContent);
  expect(withdrawn.some(text => text?.includes("先前要求"))).toBe(true);
  expect(withdrawn.some(text => text?.includes("旧要求"))).toBe(true);

  await userEvent.click(tab("zh-CN", "tasks"));
  expect(revisionPanel().querySelector('input[type="checkbox"]')).toBeTruthy();
});

test.each(scenes)("$stage / $locale：已批准后只保留恢复投影，不重开撤销或重新判定确认资格", async ({ stage, locale }) => {
  const harness = await mount(stage, locale, { approved: true, eligibility: "unavailable" });
  const retry = () => [...host!.querySelectorAll("section button")].find(button => button.textContent?.trim() === harness.t.definitionRetry) as HTMLButtonElement;
  expect(retry().textContent).toBe(harness.t.definitionRetry);
  expect(retry().disabled).toBe(false);
  await tabThrough([retry(), element("[data-after]")]);
  expect(harness.commands).toHaveLength(0);
  await userEvent.click(retry());
  await expect.poll(() => harness.commands.length).toBe(1);
  expect(retry().disabled).toBe(true);
  const first = harness.commands[0]!;
  expect(first.args).toEqual({ projectId: harness.change.projectId, changeId: harness.change.id,
    operation: "approve", expectedRevision: 17, description: null,
    commandId: harness.operation()!.id, outputLocale: locale });
  first.response.resolve({ code: 30003, message: "受控文件投影失败", data: null });
  await expect.poll(() => harness.operation()?.busy).toBe(false);
  expect(retry().disabled).toBe(false);
  expect(harness.change.definitionRevision?.approved).toBe(true);
  expect(harness.commands).toHaveLength(1);
  await userEvent.click(retry());
  await expect.poll(() => harness.commands.length).toBe(2);
  expect(harness.commands[1]!.args).toEqual(first.args);
  harness.commands[1]!.response.resolve(harness.change);
  await expect.poll(() => harness.operation()?.busy).toBe(false);
  expect(harness.operation()?.error).toBeNull();
  expect(retry().textContent).toBe(harness.t.definitionRetry);
});

