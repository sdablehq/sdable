import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { createElement, type ReactNode } from "react";
import { zhCN } from "../../i18n/locales/zh-CN";
import { ERROR_CODES } from "../../lib/errorCatalog";
import type { ProgressNode } from "../../components/ui/progressNodes";
import { ProgressSteps } from "../../components/ui/ProgressSteps";
import type { PreparationSnapshot, StorageUpgradeStep } from "../../types/storage";
import { projectOpeningNodes, projectOpeningProgressIdentity } from "./projectOpeningProgress";
import { projectOpeningReadsReady, sameProjectOpeningIdentity } from "./projectOpeningRead";
import { storageUpgradeNodes } from "./storageUpgradeProgress";

const completed = { status: "completed" as const, error: null };
const failed = (message: string) => ({ status: "failed" as const, error: new Error(message) });
const projectIdentity = { attempt: 1, projectId: "A", sourcePath: "/A", managementPath: "/A/.sdable" };
const preparation = (steps: StorageUpgradeStep[] = []): PreparationSnapshot => ({
  requestId: "preparation:A", scope: "project:A", projectId: "A", projectSourcePath: "/A", projectManagementPath: "/A/.sdable",
  revision: 1, status: "ready", lifecyclePhase: "Active", phase: "Open", startedAtMs: 1000, finishedAtMs: 2000,
  error: null, objects: steps.length ? [{ objectId: "project.layout", sourceVersion: "1", targetVersion: "4", committedVersion: "2",
    status: "active", phase: "Convert", error: null, steps }] : [],
});
const progress = (reads: Parameters<typeof projectOpeningNodes>[0]["reads"] = {}, hasSetup = false, dataReady = true) => projectOpeningNodes({
  preparation: preparation(), reads, hasSetup, dataReady, locale: "zh-CN", t: zhCN,
});
function flatten(nodes: readonly ProgressNode[]): ProgressNode[] {
  return nodes.flatMap(node => [node, ...flatten(node.children ?? [])]);
}
function node(nodes: readonly ProgressNode[], id: string): ProgressNode {
  return flatten(nodes).find(item => item.id === id)!;
}
function markup(content: ReactNode) { return renderToStaticMarkup(content); }

describe("project opening facts and original admission", () => {
  it.each([ ["Quiescing", "preparing", "正在收束项目工作", "running"], ["Closing", "blocked", "项目关闭失败", "failed"], ["Inactive", "closed", "项目已关闭", "success"] ] as const)("projects %s without old opening results", (lifecyclePhase, status, label, expected) => {
    const host: PreparationSnapshot = { ...preparation(), lifecyclePhase, status };
    const items = projectOpeningNodes({ preparation: host, dataReady: false, hasSetup: false, reads: { workspace: completed }, locale: "zh-CN", t: zhCN });
    expect(items).toHaveLength(1);
    expect(items[0]?.title).toBe(label);
    expect(items[0]?.status).toBe(expected);
  });
  it("retains committed preparation and waits for activation, including its failure", () => {
    const steps: StorageUpgradeStep[] = [{ id: "upgrade", sourceVersion: "30", targetVersion: "31", status: "completed", phase: "Verify", error: null }];
    const activating: PreparationSnapshot = { ...preparation(steps), lifecyclePhase: "Activating", status: "preparing" };
    const view = (host: PreparationSnapshot) => projectOpeningNodes({ preparation: host, dataReady: false, hasSetup: false, reads: {}, locale: "zh-CN", t: zhCN });
    expect(node(view(activating), "opening:preparation").status).toBe("success");
    expect(node(view(activating), "opening:activation").status).toBe("running");
    expect(node(view(activating), "storage:project.layout:upgrade").status).toBe("success");
    const blocked = { ...activating, status: "blocked" as const, error: { code: ERROR_CODES.startupPreparation, message: "激活失败", data: { technicalDetail: "恢复失败" } } };
    expect(node(view(blocked), "opening:preparation").status).toBe("success");
    expect(node(view(blocked), "opening:activation").status).toBe("failed");
    expect(markup(node(view(blocked), "opening:activation").diagnostic)).toContain("恢复失败");
  });
  it.each(["preparing", "blocked", "removed"] as const)("projects only the original removal facts when Host is %s", status => {
    const host: PreparationSnapshot = { ...preparation(), phase: "Remove", status,
      lifecyclePhase: status === "blocked" ? "Closing" : status === "removed" ? "Inactive" : "Quiescing",
      error: status === "blocked" ? { code: ERROR_CODES.startupPreparation, message: "Project removal failed",
        data: { technicalDetail: "原移除请求未能结清" } } : null };
    const before = structuredClone(host);
    const items = projectOpeningNodes({ preparation: host, dataReady: false, hasSetup: true,
      reads: { workspace: failed("旧工作台读取失败") }, locale: "zh-CN", t: zhCN });
    expect(items).toHaveLength(1);
    expect(items[0]!.status).toBe(status === "removed" ? "success" : status === "blocked" ? "failed" : "running");
    const html = renderToStaticMarkup(createElement(ProgressSteps, {
      identity: "opening:remove", items, locale: "zh-CN", label: zhCN.projectOpeningTitle,
    }));
    expect(html).toContain(status === "removed" ? "项目已移除" : "恢复项目移除");
    if (status === "blocked") expect(markup(items[0]!.diagnostic)).toContain("原移除请求未能结清");
    expect(html).not.toContain(zhCN.projectOpeningData);
    expect(html).not.toContain("旧工作台读取失败");
    expect(host).toEqual(before);
  });

  it("opens after activation even when a surface read has failed or has not started", () => {
    const reads = { workspace: completed, Draft: completed, Running: failed("首屏读取失败") };
    expect(projectOpeningReadsReady({}, false)).toBe(true);
    expect(projectOpeningReadsReady(reads, false)).toBe(true);
    const items = progress(reads);
    expect(items.map(item => item.id)).toEqual(["opening:preparation", "opening:activation"]);
    expect(items.map(item => item.status)).toEqual(["success", "success"]);
  });

  it("retains the optional setup gate, failure diagnosis and a new attempt's independent display identity", () => {
    const reads = { setup: failed("建立规范失败") };
    const before = structuredClone(reads);
    const items = progress(reads, true);
    expect(node(items, "opening:setup").dependsOn).toEqual(["opening:activation"]);
    expect(markup(node(items, "opening:setup").diagnostic)).toContain("建立规范失败");
    expect(projectOpeningReadsReady({}, true)).toBe(false);
    expect(projectOpeningReadsReady({ setup: completed }, true)).toBe(true);
    expect(reads).toEqual(before);
    expect(flatten(progress()).some(item => item.id === "opening:setup")).toBe(false);
    expect(projectOpeningProgressIdentity({ ...projectIdentity })).toBe(projectOpeningProgressIdentity(projectIdentity));
    for (const next of [{ ...projectIdentity, attempt: 2 }, { ...projectIdentity, projectId: "B" }, { ...projectIdentity, sourcePath: "/new" }]) {
      expect(sameProjectOpeningIdentity(projectIdentity, next)).toBe(false);
      expect(projectOpeningProgressIdentity(next)).not.toBe(projectOpeningProgressIdentity(projectIdentity));
    }
  });
});

describe("Host storage plan projection", () => {
  it("preserves committed prefix, failure and pending successor without settling the object", () => {
    const steps: StorageUpgradeStep[] = ["completed", "failed", "pending"].map((status, index) => ({
      id: `migration-${index + 1}`, sourceVersion: String(index + 1), targetVersion: String(index + 2),
      status: status as StorageUpgradeStep["status"], phase: null, error: null,
    }));
    const snapshot = preparation(steps);
    snapshot.objects![0]!.steps[1]!.error = { code: ERROR_CODES.startupPreparation, message: "应用数据准备失败，请查看具体原因。",
      data: { technicalDetail: "转换失败，原件保留" } };
    const original = structuredClone(snapshot);
    const items = storageUpgradeNodes(snapshot, zhCN, "zh-CN");
    const children = items[0]!.children!;
    expect(items[0]!.status).toBe("running");
    expect(children.map(item => item.status)).toEqual(["success", "failed", "pending"]);
    expect(children[1]!.dependsOn).toEqual([children[0]!.id]);
    expect(children[2]!.dependsOn).toEqual([children[1]!.id]);
    expect(markup(children[1]!.diagnostic)).toContain("转换失败，原件保留");
    expect(markup(items[0]!.detail)).toContain(zhCN.storageUpgradeCommittedVersion("2"));
    expect(snapshot).toEqual(original);

    const remaining = storageUpgradeNodes(preparation(steps.slice(1)), zhCN, "zh-CN");
    expect(remaining[0]!.children!.map(item => item.id)).toEqual(children.slice(1).map(item => item.id));
    expect(remaining[0]!.children![0]!.dependsOn).toEqual([]);
    expect(storageUpgradeNodes(preparation(), zhCN, "zh-CN")).toEqual([]);
    expect(node(progress(), "opening:preparation").children).toBeUndefined();
  });
});
