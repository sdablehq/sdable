import { afterEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { ChangeVerification } from "./ChangeVerification";
import type { Change, Requirement } from "../../types/change";
import type { EvidenceBinding, EvidenceKind, EvidenceRecord } from "../../types/evidence";
import type { ChangeReadProjection } from "../../types/projection";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

const t = locales["zh-CN"];
const kindLabels: Record<EvidenceKind, string> = { text: t.evidenceText, code: t.evidenceCode, terminal: t.evidenceTerminal, image: t.evidenceImage };
const projectId = "verification-project", changeId = "verification-change", attemptId = "verification-attempt";
const change = changeFixture({ id: changeId, projectId, stage: "Running", attemptId });
const requirements: Requirement[] = [
  { id: "requirement:approved", changeId, kind: "openSpec", spec: "session/export", operation: "modified",
    content: "导出后的内容可以重新读回。", scenarios: [], contentFingerprint: "fp:approved" },
  { id: "requirement:save", changeId, kind: "openSpec", spec: "session/settings", operation: "modified",
    content: "保存后的标题在正常关闭和强制退出后都能恢复。", scenarios: ["**正常关闭**后重新打开，标题读回 A。"], contentFingerprint: "fp:save" },
  { id: "requirement:shared", changeId, kind: "openSpec", spec: "session/history", operation: "modified",
    content: "历史记录继续可读。", scenarios: [], contentFingerprint: "fp:shared" },
];
const evidence: EvidenceRecord[] = [
  { id: "evidence:terminal", projectId, changeId, attemptId, observerSession: "session:capture", source: "hostObservation",
    kind: "terminal", contentHash: "sha256:terminal", summary: "保存标题 A 后正常关闭，重开读回 A。", content: "title: A" },
  { id: "evidence:image", projectId, changeId, attemptId, observerSession: null, source: "hostObservation",
    kind: "image", contentHash: "sha256:image", summary: null, content: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'/%3E" },
  { id: "evidence:unbound", projectId, changeId, attemptId, observerSession: null, source: "hostObservation",
    kind: "code", contentHash: "sha256:unbound", summary: null, content: "export const value = 1;" },
];
const evidenceBindings: EvidenceBinding[] = [
  { id: "binding:terminal", evidenceId: "evidence:terminal", requirementKey: "requirement:save",
    applicabilityRationale: "写入与重开读回值一致，覆盖正常关闭场景。", limitations: ["本次只执行了正常关闭。", "本次只执行了正常关闭。"],
    source: "agentReport", materialBasis: "git-material:current" },
  { id: "binding:image-save", evidenceId: "evidence:image", requirementKey: "requirement:save",
    applicabilityRationale: "图片证明标题区域。", limitations: [], source: "humanAdmission", materialBasis: "git-material:current" },
  { id: "binding:image-shared", evidenceId: "evidence:image", requirementKey: "requirement:shared",
    applicabilityRationale: "同一材料用于历史需求。", limitations: ["仅覆盖历史分页。"], source: "agentReport", materialBasis: "git-material:current" },
];
const requirementEvidence: ChangeReadProjection["requirementEvidence"] = [
  { requirementKey: "requirement:approved", evidenceIds: [], bindingIds: [],
    status: "approved", reviewSummary: "导出内容可重新读回。", reviewReason: null, evidenceFeedback: [] },
  { requirementKey: "requirement:save", evidenceIds: ["evidence:terminal", "evidence:image"], bindingIds: ["binding:terminal", "binding:image-save"],
    status: "notApproved", reviewSummary: "正常重开已验证，强制退出后的恢复尚待验证。",
    reviewReason: "## 复核说明\n\n**强制退出**后的恢复仍缺少读回记录。",
    evidenceFeedback: [{ bindingId: "binding:terminal", reason: "强制退出后的恢复仍缺读回记录。" }] },
  { requirementKey: "requirement:shared", evidenceIds: ["evidence:image"], bindingIds: ["binding:image-shared"],
    status: "unverified", reviewSummary: null, reviewReason: null, evidenceFeedback: [] },
];
const bindingStates: ChangeReadProjection["bindings"] = [
  { bindingId: "binding:terminal", stale: false, missingRationale: false },
  { bindingId: "binding:image-save", stale: null, missingRationale: false },
  { bindingId: "binding:image-shared", stale: true, missingRationale: true },
];

let container: HTMLElement | undefined;
afterEach(async () => { await cleanupReact(); container?.remove(); container = undefined; });

type RenderOverrides = {
  requirementEvidence?: ChangeReadProjection["requirementEvidence"];
  requirements?: Requirement[];
  evidence?: EvidenceRecord[];
  evidenceBindings?: EvidenceBinding[];
  recordedReview?: boolean;
  stage?: Change["stage"];
  requestedRequirement?: { requirementKey: string } | null;
};

async function render(overrides: RenderOverrides = {}, configure?: (element: HTMLElement) => void) {
  container = document.body.appendChild(document.createElement("div"));
  configure?.(container);
  const onViewEvidence = vi.fn();
  await renderReact(<ChangeVerification locale="zh-CN" change={{ ...change, stage: overrides.stage ?? change.stage }} t={t} bindingStates={bindingStates}
    requirementEvidence={overrides.requirementEvidence ?? requirementEvidence} recordedReview={overrides.recordedReview ?? false}
    requirements={overrides.requirements ?? requirements} evidence={overrides.evidence ?? evidence} evidenceBindings={overrides.evidenceBindings ?? evidenceBindings}
    evidenceKindLabel={(kind) => kindLabels[kind]}
    requestedRequirement={overrides.requestedRequirement ?? null}
    onViewEvidence={onViewEvidence} />, { container });
  return { onViewEvidence, scope: (key: string) => container!.querySelector<HTMLElement>(`[data-requirement-key="${key}"]`)! };
}
const visiblePanels = (scope: HTMLElement) => [...scope.querySelector(".requirement-evidence-panel")!.children]
  .filter((node): node is HTMLElement => node instanceof HTMLElement && !node.hidden);
const rows = () => [...container!.querySelectorAll<HTMLElement>(".execution-verification__requirement")];
const totals = () => Object.fromEntries(
  [...container!.querySelectorAll<HTMLElement>(".execution-verification__total")].map(node => [
    node.dataset.status,
    { text: node.textContent, count: node.querySelector("strong")?.textContent },
  ]),
);

test("连续列表按三态排序并保留定义编号，汇总每项需求只计一次", async () => {
  const { scope } = await render();
  expect(totals()).toEqual({
    approved: { text: "已通过1", count: "1" },
    notApproved: { text: "未通过1", count: "1" },
    unverified: { text: "未验证1", count: "1" },
  });
  const ordered = rows();
  expect(ordered.map(row => row.dataset.requirementKey)).toEqual([
    "requirement:save", "requirement:shared", "requirement:approved",
  ]);
  expect(ordered.map(row => row.querySelector(".requirement-title__number")?.textContent)).toEqual(["02", "03", "01"]);
  expect(ordered.map(row => row.querySelector(".requirement-title__text")?.textContent)).toEqual([
    "session/settings", "session/history", "session/export",
  ]);
  for (const row of ordered) {
    expect(row.querySelector(".requirement-title")?.getAttribute("aria-expanded")).toBe("true");
    expect(row.querySelector<HTMLElement>(".requirement-body")?.hidden).toBe(false);
  }
  const save = scope("requirement:save");
  const verdict = save.querySelector<HTMLElement>(".requirement-review__verdict")!;
  const entry = verdict.querySelector("button")!;
  expect(entry.getAttribute("aria-label")).toBe("查看复核理由");
  expect(entry.textContent).toBe("未通过");
  expect(verdict.closest(".requirement-heading")).not.toBeNull();
  expect(save.querySelector(".requirement-review__summary")!.textContent).toBe("正常重开已验证，强制退出后的恢复尚待验证。");
  expect(save.textContent).not.toContain("复核结论");
  expect(save.textContent).not.toContain("相关证据");
  const shared = scope("requirement:shared");
  expect(shared.textContent).toContain("尚未形成复核结论");
  expect(shared.textContent).toContain("未验证");
});

test("默认直接读原文与 Scenario，实测偏差紧邻预期，收起不改变编号位置与焦点", async () => {
  const { scope } = await render();
  const save = scope("requirement:save");
  expect(save.textContent).toContain("保存后的标题在正常关闭和强制退出后都能恢复。");
  expect(save.textContent).toContain("正常关闭");
  const content = save.querySelector<HTMLElement>(".requirement-content__body")!;
  const summary = save.querySelector<HTMLElement>(".requirement-review__summary")!;
  expect(content.compareDocumentPosition(summary) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  const title = save.querySelector<HTMLButtonElement>(".requirement-title")!;
  const beforeOrder = rows().map(row => row.dataset.requirementKey);
  title.focus();
  await userEvent.click(title);
  await expect.poll(() => title.getAttribute("aria-expanded")).toBe("false");
  expect(save.querySelector<HTMLElement>(".requirement-body")!.hidden).toBe(true);
  expect(rows().map(row => row.dataset.requirementKey)).toEqual(beforeOrder);
  expect(save.querySelector(".requirement-title__number")!.textContent).toBe("02");
  expect(document.activeElement).toBe(title);
  await userEvent.click(title);
  await expect.poll(() => title.getAttribute("aria-expanded")).toBe("true");
  expect(save.querySelector<HTMLElement>(".requirement-body")!.hidden).toBe(false);
  expect(rows().map(row => row.dataset.requirementKey)).toEqual(beforeOrder);
});

test("结论行以复核理由入口开头，完整理由弹窗返回原入口", async () => {
  const { scope } = await render();
  const save = scope("requirement:save");
  const entry = save.querySelector<HTMLButtonElement>(".requirement-review__verdict button")!;
  entry.focus();
  await userEvent.click(entry);
  const dialog = document.querySelector<HTMLElement>(".requirement-reason-dialog")!;
  expect(dialog.textContent).toContain("复核理由");
  expect(dialog.textContent).toContain("验收项 2 · session/settings");
  expect(dialog.textContent).toContain("未通过");
  expect(dialog.textContent).toContain("强制退出后的恢复仍缺少读回记录。");
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => document.querySelector(".requirement-reason-dialog")).toBeNull();
  expect(document.activeElement).toBe(entry);
});

test("证据页签按绑定展示，选中材料常显原件、摘要与详情", async () => {
  const { scope, onViewEvidence } = await render();
  const save = scope("requirement:save");
  const tabs = [...save.querySelectorAll<HTMLButtonElement>(".requirement-evidence-tabs [role=tab]")];
  expect(tabs.map(tab => tab.textContent)).toEqual(["证据 1", "证据 2"]);
  expect(tabs.map(tab => tab.getAttribute("aria-label"))).toEqual(["证据 1 · 终端", "证据 2 · 图像"]);
  expect(getComputedStyle(save.querySelector<HTMLElement>(".requirement-evidence-tabs")!).flexWrap).toBe("wrap");

  const first = visiblePanels(save)[0]!;
  expect(first.querySelector("button")!.getAttribute("aria-label")).toBe("查看原始材料");
  expect(first.querySelector(".requirement-evidence__summary")!.textContent).toBe("摘要保存标题 A 后正常关闭，重开读回 A。");
  const details = first.querySelector<HTMLElement>(".requirement-evidence__details")!;
  expect(details.querySelector("details")).toBeNull();
  expect(details.textContent).toContain("提交来源");
  expect(details.textContent).toContain("Agent 报告");
  expect(details.textContent).toContain("适用理由");
  expect(details.textContent).toContain("已知限制");
  expect([...details.querySelectorAll("dd ul li")].map(item => item.textContent)).toEqual(["本次只执行了正常关闭。"]);
  expect(details.textContent).toContain("复核反馈");
  expect(details.textContent).toContain("强制退出后的恢复仍缺读回记录。");
  expect(details.textContent).toContain("采集者");
  expect(details.textContent).toContain("session:capture");
  await userEvent.click(first.querySelector("button")!);
  expect(onViewEvidence).toHaveBeenLastCalledWith(evidence[0]);

  await userEvent.click(tabs[1]!);
  const second = visiblePanels(save)[0]!;
  expect(second.querySelector(".requirement-evidence__summary")!.textContent).toBe("摘要无");
  expect(save.querySelector(".requirement-review__summary")!.textContent).toContain("正常重开已验证，强制退出后的恢复尚待验证。");
  expect(second.textContent).toContain("当前适用性尚未确定");
  await userEvent.click(second.querySelector("button")!);
  expect(onViewEvidence).toHaveBeenLastCalledWith(evidence[1]);

  const shared = scope("requirement:shared");
  expect(shared.textContent).toContain("尚未形成复核结论");
  expect(shared.querySelector(".requirement-review__verdict button")).toBeNull();
  const sharedTabs = [...shared.querySelectorAll<HTMLButtonElement>(".requirement-evidence-tabs [role=tab]")];
  expect(sharedTabs[0]!.textContent).toBe("证据 1");
  expect(sharedTabs[0]!.getAttribute("aria-label")).toBe("证据 1 · 图像");
  expect(shared.textContent).not.toContain("系统观察");
  expect(shared.textContent).toContain("basis 已过期");
  expect(shared.textContent).toContain("缺少适用理由");
  expect(shared.textContent).toContain("仅覆盖历史分页。");
  await userEvent.click(visiblePanels(shared)[0]!.querySelector("button")!);
  expect(onViewEvidence).toHaveBeenLastCalledWith(evidence[1]);
});

test("未绑定材料与需求证据共用页签、类型图标和详情", async () => {
  const { onViewEvidence } = await render();
  const section = container!.querySelector<HTMLElement>(".execution-workspace__unbound")!;
  expect(section.querySelector("h3")!.textContent).toBe("未绑定材料");
  const tabs = [...section.querySelectorAll<HTMLButtonElement>(".requirement-evidence-tabs [role=tab]")];
  expect(tabs.map(tab => tab.textContent)).toEqual(["材料 1"]);
  expect(tabs[0]!.getAttribute("aria-label")).toBe("材料 1 · 代码");
  const panel = section.querySelector<HTMLElement>(".requirement-evidence-panel > div:not([hidden])")!;
  expect(panel.querySelector(".requirement-evidence__summary")!.textContent).toBe("摘要无");
  expect(panel.textContent).toContain("提交来源");
  expect(panel.textContent).toContain("系统观察");
  expect(panel.textContent).toContain("采集者");
  expect(panel.textContent).toContain("未知");
  await userEvent.click(panel.querySelector("button")!);
  expect(onViewEvidence).toHaveBeenLastCalledWith(expect.objectContaining({ id: "evidence:unbound" }));
});

test("无绑定材料时显示中性空态，零项需求仍区分于未知", async () => {
  const { scope } = await render({
    requirements: [requirements[0]!],
    evidence: [evidence[2]!],
    evidenceBindings: [],
    requirementEvidence: [{ requirementKey: "requirement:approved", evidenceIds: [], bindingIds: [], status: "approved",
      reviewSummary: "导出内容可重新读回。", reviewReason: null, evidenceFeedback: [] }],
  });
  expect(scope("requirement:approved").textContent).toContain(t.evidenceNotProvided);
  expect(container!.textContent).not.toContain("相关证据");
});

test("零项需求显示实际零计数且不宣称全部通过", async () => {
  await render({ requirements: [], evidence: [], evidenceBindings: [], requirementEvidence: [], stage: "Ready" });
  expect(totals()).toEqual({
    approved: { text: "已通过0", count: "0" },
    notApproved: { text: "未通过0", count: "0" },
    unverified: { text: "未验证0", count: "0" },
  });
  expect(rows()).toHaveLength(0);
  expect(container!.textContent).not.toContain("全部通过");
});

test("指定需求时保持定义顺序并定位展开原需求", async () => {
  const { scope } = await render({ requestedRequirement: { requirementKey: "requirement:approved" } });
  expect(rows().map(row => row.dataset.requirementKey)).toEqual([
    "requirement:approved", "requirement:save", "requirement:shared",
  ]);
  const approved = scope("requirement:approved");
  await expect.poll(() => document.activeElement).toBe(approved.querySelector(".requirement-title"));
  expect(approved.querySelector(".requirement-title")?.getAttribute("aria-expanded")).toBe("true");
});

test("展开收起和切换材料不清空连续列表的阅读位置", async () => {
  const long = "保存后的标题在正常关闭和强制退出后都能恢复。".repeat(32);
  const longRequirements = requirements.map((item, index) => index < 2 ? { ...item, content: item.content + long, scenarios: [item.scenarios[0] ?? "", long] } : item);
  const { scope } = await render({ requirements: longRequirements }, element => {
    element.className = "stage-book__page-scroll";
    element.style.height = "220px";
    element.style.width = "520px";
    element.style.overflow = "auto";
  });
  await vi.waitFor(() => expect(container!.scrollHeight).toBeGreaterThan(container!.clientHeight + 180));
  container!.style.scrollBehavior = "auto";
  await vi.waitFor(() => expect(getComputedStyle(container!).scrollBehavior).toBe("auto"));
  container!.scrollTop = 120;
  expect(container!.scrollTop).toBe(120);
  const save = scope("requirement:save");
  const before = container!.scrollTop;
  const tabs = [...save.querySelectorAll<HTMLButtonElement>(".requirement-evidence-tabs [role=tab]")];
  flushSync(() => tabs[1]!.click());
  expect(tabs[1]!.getAttribute("aria-selected")).toBe("true");
  expect(container!.scrollTop).toBe(before);
  const title = save.querySelector<HTMLButtonElement>(".requirement-title")!;
  title.focus({ preventScroll: true });
  flushSync(() => title.click());
  expect(title.getAttribute("aria-expanded")).toBe("false");
  expect(container!.scrollTop).toBe(before);
  expect(document.activeElement).toBe(title);
  flushSync(() => title.click());
  expect(title.getAttribute("aria-expanded")).toBe("true");
  expect(container!.scrollTop).toBe(before);
  expect(document.activeElement).toBe(title);
});

test("Done 按固定评定展示结论，不标注工作区适用性待验证", async () => {
  const { scope } = await render({ recordedReview: true, stage: "Done" });
  const save = scope("requirement:save");
  expect(save.textContent).toContain("未通过");
  expect(save.textContent).not.toContain("当前工作区的适用性尚未验证");
  await userEvent.click(save.querySelector<HTMLButtonElement>(".requirement-review__verdict button")!);
  const dialog = document.querySelector<HTMLElement>(".requirement-reason-dialog")!;
  expect(dialog.textContent).toContain("未通过");
  expect(dialog.textContent).not.toContain("适用性尚未验证");
});

test("有结论缺摘要时保留状态与理由入口，历史记录标明适用性", async () => {
  const sharedReason = { ...requirementEvidence[2]!, status: "approved" as const, reviewSummary: null, reviewReason: "历史复核理由保留。" };
  const { scope } = await render({ requirementEvidence: [requirementEvidence[0]!, requirementEvidence[1]!, sharedReason], recordedReview: true });
  const shared = scope("requirement:shared");
  const row = shared.querySelector<HTMLElement>(".requirement-review__verdict")!;
  expect(row.querySelector("button")?.getAttribute("aria-label")).toBe("查看复核理由");
  expect(row.textContent).toBe("已通过");
  expect(shared.textContent).toContain("当前工作区的适用性尚未验证");
  await userEvent.click(row.querySelector("button")!);
  const dialog = document.querySelector<HTMLElement>(".requirement-reason-dialog")!;
  expect(dialog.textContent).toContain("历史复核理由保留。");
  expect(dialog.textContent).toContain("已通过");
  expect(dialog.textContent).toContain("当前工作区的适用性尚未验证");
});
