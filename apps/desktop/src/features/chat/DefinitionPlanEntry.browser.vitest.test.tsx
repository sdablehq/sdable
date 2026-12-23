import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { ChatWorkspace } from "./ChatWorkspace";
import { DefinitionPlanWorkspace } from "./DefinitionPlanWorkspace";
import type { DefinitionPlan } from "./definitionPlanHistory";
import { planRecord } from "./definitionPlanTestFixtures";
import type { DefinitionPlanRecord, DefinitionReviewState } from "../../types/session";

let container: HTMLDivElement | undefined;

afterEach(async () => {
  await cleanupReact();

  container = undefined;
});

const review = {
  version: 1 as const,
  locale: "zh-CN" as const,
  description: "方案正文",
  documents: { proposal: "提案", design: "设计", tasks: "任务", specs: [] },
};

function plan(state: DefinitionReviewState, extra: Partial<DefinitionPlan["projection"]> = {}): DefinitionPlan {
  return {
    id: state, proposalEventId: `event-${state}`, review, current: true, readOnly: false,
    projection: { state, reason: null, diagnostics: [], ...extra },
  };
}

async function entry(plans: DefinitionPlan[], complete = false, hasRecord = true, latest: string | null = plans[0]?.proposalEventId ?? null, records?: DefinitionPlanRecord[], refreshMaterials?: () => Promise<unknown>) {
  const observed = records ?? (latest ? [planRecord("plan:entry", latest, {
    createdChange: complete ? { id: "change:entry", projectId: "project:entry", title: "已创建", description: "正文", stage: "Draft" } : null,
  })] : []);
  container ??= document.body.appendChild(document.createElement("div"));

  await renderReact(<ChatWorkspace projectPlanEntry={{ complete, available: hasRecord && observed.some(record => !record.abandoned), retry: () => {} }} sessionViews={["definition-plan"]} scope="global" changeContext={null} title="会话" chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
      <DefinitionPlanWorkspace records={observed.map(record => {
        const version = plans.find(plan => plan.proposalEventId === record.latestProposalEventId);
        return version ? { ...record, review: version.review } : record;
      })} identity="entry" locale="zh-CN" renderActions={() => null} refreshMaterials={refreshMaterials}
        materialRead={{ loaded: true, loading: false, error: null }}>
        {null}
      </DefinitionPlanWorkspace>
    </ChatWorkspace>, { container: container! });
  return container.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
}

test("无持久记录时不挂方案入口", async () => {
  expect(await entry([], undefined, false)).toBeNull();
});

test("已有持久关联但正文不可读时仍可打开面板", async () => {
  const button = await entry([], undefined, true, "known-unreadable");
  expect(button.disabled).toBe(false);
  flushSync(() => button.click());
  expect(document.querySelector("dialog")?.textContent).toContain("方案正文不可读");
});

test("已有可读方案时按钮可点击，创建 Change 前不显示完成勾", async () => {
  const button = await entry([plan("validated")]);
  expect(button.disabled).toBe(false);
  expect(button.querySelector(".definition-plan-entry__done")).toBeNull();
});

test("已生成 Change 时按钮可点击并显示完成勾", async () => {
  const button = await entry([plan("validated")], true);
  expect(button.disabled).toBe(false);
  expect(button.querySelector(".definition-plan-entry__done")).toBeTruthy();
});

test("材料读取期间刷新图标禁用，完成后保留所选方案", async () => {
  const request = Promise.withResolvers<unknown>();
  const refresh = vi.fn(() => request.promise);
  const button = await entry([plan("validated")], false, true, "event-validated", undefined, refresh);
  flushSync(() => button.click());
  const dialog = document.querySelector("dialog")!;
  const refreshButton = dialog.querySelector<HTMLButtonElement>('[aria-label="刷新方案材料与资格"]')!;
  expect(refreshButton.disabled).toBe(false);
  await userEvent.click(refreshButton);
  expect(refresh).toHaveBeenCalledTimes(1);
  expect(refreshButton.disabled).toBe(true);
  request.resolve(null);
  await vi.waitFor(() => expect(refreshButton.disabled).toBe(false));
  expect(dialog.querySelector("header small")?.textContent).toBe("plan:entry");
  expect([...dialog.querySelectorAll<HTMLElement>('[role="tab"]')].find(tab => tab.getAttribute("aria-selected") === "true")?.textContent).toBe("方案1");
});

test("已接纳确认但尚无 Change 回执时仍可打开方案", async () => {
  const a = plan("validated");
  const records = [planRecord("plan:entry", a.proposalEventId, { currentProposalEventId: null, versionConfirmed: true })];
  const button = await entry([a], undefined, true, a.proposalEventId, records);
  expect(button.disabled).toBe(false);
  expect(button.querySelector(".definition-plan-entry__done")).toBeNull();
});

test("集合无可读正文时在面板内展示诊断；全部放弃后隐藏入口", async () => {
  const records = [planRecord("plan:entry", "unreadable", { diagnostics: [new Error("原准备材料读取失败")] })];
  let button = await entry([], undefined, true, "unreadable", records);
  expect(button.disabled).toBe(false);
  expect(button.querySelector("svg")).not.toBeNull();
  expect(button.querySelector(".definition-plan-entry__done")).toBeNull();
  flushSync(() => button.click());
  expect(document.querySelector("dialog")?.textContent).toContain("原准备材料读取失败");
  button = await entry([], undefined, true, "unreadable", records.map(record => ({ ...record, abandoned: true })));
  expect(button).toBeNull();
});

test("全部有效方案有精确回执才显示完成勾，放弃项不参与", async () => {
  const a = plan("validated");
  const receipt = { id: "change:A", projectId: "project:A", title: "A", description: "A", stage: "Draft" as const };
  const records = [planRecord("plan:entry", a.proposalEventId, { terminal: true, createdChange: receipt }), planRecord("plan:B", "B:unreadable")];
  expect((await entry([a], undefined, true, a.proposalEventId, records)).querySelector(".definition-plan-entry__done")).toBeNull();
  records[1] = { ...records[1]!, abandoned: true };
  expect((await entry([a], true, true, a.proposalEventId, records)).querySelector(".definition-plan-entry__done")).toBeTruthy();
});
