import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { ChangeVerification } from "./ChangeVerification";
import type { Requirement } from "../../types/change";
import type { EvidenceBinding, EvidenceKind, EvidenceRecord } from "../../types/evidence";
import type { ChangeReadProjection } from "../../types/projection";
import "../../styles/app.scss";

const t = locales["zh-CN"];
const kindLabels: Record<EvidenceKind, string> = { text: t.evidenceText, code: t.evidenceCode, terminal: t.evidenceTerminal, image: t.evidenceImage };
const projectId = "verification-project", changeId = "verification-change", attemptId = "verification-attempt";
const change = changeFixture({ id: changeId, projectId, stage: "Running", attemptId });
const requirements: Requirement[] = [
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

async function render(overrides: { requirementEvidence?: ChangeReadProjection["requirementEvidence"]; recordedReview?: boolean; stage?: "Running" | "Done" } = {}) {
  container = document.body.appendChild(document.createElement("div"));
  const onViewEvidence = vi.fn();
  await renderReact(<ChangeVerification locale="zh-CN" change={{ ...change, stage: overrides.stage ?? change.stage }} t={t} bindingStates={bindingStates}
    requirementEvidence={overrides.requirementEvidence ?? requirementEvidence} recordedReview={overrides.recordedReview ?? false}
    requirements={requirements} evidence={evidence} evidenceBindings={evidenceBindings}
    evidenceKindLabel={(kind) => kindLabels[kind]}
    onViewEvidence={onViewEvidence} />, { container });
  return { onViewEvidence, scope: (key: string) => container!.querySelector<HTMLElement>(`[data-requirement-key="${key}"]`)! };
}
const visiblePanels = (scope: HTMLElement) => [...scope.querySelector(".requirement-evidence-panel")!.children]
  .filter((node): node is HTMLElement => node instanceof HTMLElement && !node.hidden);
const requirementTabs = () => [...container!.querySelectorAll<HTMLButtonElement>(".requirement-switcher [role=tab]")];

test("结论行以复核理由入口开头，完整理由弹窗返回原入口", async () => {
  const { scope } = await render();
  const save = scope("requirement:save");
  const verdict = save.querySelector<HTMLElement>(".requirement-review__verdict")!;
  const [entry, status, summary] = [...verdict.children] as HTMLElement[];
  expect(entry!.tagName).toBe("BUTTON");
  expect(entry!.textContent).toBe("查看复核理由");
  expect(status!.textContent).toBe("未通过");
  expect(summary!.textContent).toBe("正常重开已验证，强制退出后的恢复尚待验证。");
  expect(save.textContent).not.toContain("复核结论");
  expect(save.textContent).not.toContain("相关证据");

  entry!.focus();
  await userEvent.click(entry!);
  const dialog = document.querySelector<HTMLElement>(".requirement-reason-dialog")!;
  expect(dialog.textContent).toContain("复核理由");
  expect(dialog.textContent).toContain("需求 1 · session/settings");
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

  const first = visiblePanels(save)[0]!;
  expect(first.querySelector("button")!.textContent).toBe("查看原始材料");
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
  expect(save.querySelector(".requirement-review__verdict")!.textContent).toContain("正常重开已验证，强制退出后的恢复尚待验证。");
  expect(second.textContent).toContain("当前适用性尚未确定");
  await userEvent.click(second.querySelector("button")!);
  expect(onViewEvidence).toHaveBeenLastCalledWith(evidence[1]);

  await userEvent.click(requirementTabs()[1]!);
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
  const sharedReason = { ...requirementEvidence[1]!, status: "approved" as const, reviewSummary: null, reviewReason: "历史复核理由保留。" };
  const { scope } = await render({ requirementEvidence: [requirementEvidence[0]!, sharedReason], recordedReview: true });
  await userEvent.click(requirementTabs()[1]!);
  const shared = scope("requirement:shared");
  const row = shared.querySelector<HTMLElement>(".requirement-review__verdict")!;
  expect([...row.children].map(node => node.textContent)).toEqual(["查看复核理由", "已通过"]);
  expect(shared.textContent).toContain("当前工作区的适用性尚未验证");
  await userEvent.click(row.querySelector("button")!);
  const dialog = document.querySelector<HTMLElement>(".requirement-reason-dialog")!;
  expect(dialog.textContent).toContain("历史复核理由保留。");
  expect(dialog.textContent).toContain("已通过");
  expect(dialog.textContent).toContain("当前工作区的适用性尚未验证");
});
