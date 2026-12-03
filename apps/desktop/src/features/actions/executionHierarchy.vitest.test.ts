import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ExecutionSteps } from "./ExecutionSteps";
import { describe, expect, it } from "vitest";
import { executionHierarchy } from "./executionHierarchy";
import { knownStepDuration } from "../../components/ui/ProgressElapsedTime";
import type { ActionStep } from "../../types/action";
import { ERROR_CODES } from "../../lib/errorCatalog";

const step = (key: string, parentKey?: string): ActionStep => ({ key, status: "pending", ...(parentKey == null ? {} : { parentKey }) });

describe("optional execution containment", () => {
  it("preserves flat history and independently projects nested parallel and dependent children", () => {
    const flat = [step("old-a"), step("old-b")];
    expect(executionHierarchy(flat).roots).toEqual(flat);
    const root = step("root"); const child = step("child", "root");
    const parallel = step("parallel", "root"); const leaf = { ...step("leaf", "child"), dependsOn: ["parallel"] };
    const hierarchy = executionHierarchy([root, child, parallel, leaf]);
    expect(hierarchy.roots).toEqual([root]);
    expect(hierarchy.children.get("root")).toEqual([child, parallel]);
    expect(hierarchy.descendants("root")).toEqual([child, leaf, parallel]);
    expect(hierarchy.errors).toEqual([]);
  });
  it("keeps malformed records readable without recursive containment", () => {
    for (const steps of [[step("a", "missing")], [step("a", "b"), step("b", "a")], [step("a"), step("a")]]) {
      const hierarchy = executionHierarchy(steps);
      expect(hierarchy.errors.length).toBeGreaterThan(0);
      expect(hierarchy.roots).toEqual(steps);
      expect(hierarchy.descendants("a")).toEqual([]);
    }
  });
  it("uses each node's own known interval and leaves missing historical time unknown", () => {
    expect(knownStepDuration(1000, 6000)).toBe("5.0");
    expect(knownStepDuration(undefined, 6000)).toBeNull();
    expect(knownStepDuration(6000, 1000)).toBeNull();
    expect(knownStepDuration(1000, undefined)).toBeNull();
  });
});

describe("shared execution step rendering", () => {
  it("shows an inactive owner's last sample as history without a running clock", () => {
    const props = { executionId: "accept", locale: "zh-CN" as const, label: "progress", observedAtMs: 6000,
      steps: [{ key: "cleanup", status: "active" as const, startedAtMs: 1000, detail: "本轮删除 4 项" }] };
    const history = renderToStaticMarkup(createElement(ExecutionSteps, { ...props, historicalObservation: true }));
    expect(history).toContain("历史观察");
    expect(history).toContain("用时未知");
    expect(history).not.toContain('data-status="running"');
    const active = renderToStaticMarkup(createElement(ExecutionSteps, props));
    expect(active).toContain('data-status="running"');
    expect(active).not.toContain("记录更新时间（采样时间见详情）");
  });
  it("distinguishes the producer's unexecuted dependency failure from actual failure without rewriting either", () => {
    const blocked: ActionStep = { ...step("service:B"), status: "failed", label: "B", dependsOn: ["service:A"],
      diagnostic: { code: ERROR_CODES.previewServiceStartupFailed, message: "启动失败", data: {
        errorId: "original-B", context: { service: { failureKind: "dependencyFailed", runtimeRevision: 3, runtimeBasisDigest: "basis" } },
      } } };
    const render = (item: ActionStep) => renderToStaticMarkup(createElement(ExecutionSteps, {
      executionId: "partial", locale: "zh-CN", label: "progress", steps: [
        { ...step("service:A"), status: "failed", dependsOn: [], label: "A" }, item,
      ],
    }));
    const html = render(blocked);
    expect(html).toContain('data-status="dependency-blocked"');
    expect(html).toContain("前置失败，未执行");
    expect(blocked.status).toBe("failed");
    const unknown = render({ ...blocked, diagnostic: { code: ERROR_CODES.previewServiceStartupFailed, message: "dependencyFailed", data: null } });
    expect(unknown).not.toContain('data-status="dependency-blocked"');
  });
});
