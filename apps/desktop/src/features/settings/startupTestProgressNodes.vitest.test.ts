import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { locales } from "../../i18n/locales";
import type { ProjectStartupTestRun, StartupTestNode } from "../../types/runtime";
import { startupTestProgressNodes } from "./startupTestProgressNodes";

const service = (id: string, status: StartupTestNode["status"]): StartupTestNode => ({
  service: { id, name: id, revision: 1, formatVersion: 1, bundle: { id: "web", version: "1", digest: "bundle" },
    configuration: {}, dependsOnServiceIds: [], presentation: "embeddedWeb", timeoutSeconds: 60 },
  status, phase: "readiness", endpoint: null, error: status === "failed" ? "Provider failed" : null, logs: `logs:${id}`,
});
const run = (): ProjectStartupTestRun => ({
  id: "run", projectId: "project", selectedServiceIds: ["A", "B"], targetRef: "main", nodes: [service("A", "failed"), service("B", null)],
  status: "running", phase: "cleanup", setupStdout: "setup complete", setupStderr: "", error: "Provider failed", workspacePath: "/workspace",
  cleanupComplete: false, startedAtMs: 100, finishedAtMs: null, revision: 3,
});

describe("startup test original serial owner", () => {
  it("retains failure, unexecuted successor and cleanup without inventing completed Provider phases", () => {
    const original = run();
    const before = structuredClone(original);
    const items = startupTestProgressNodes(original, true, locales["en-US"], (_id, text) => text);
    expect(items.map(item => item.id)).toEqual(["workspace", "service:A", "service:B", "cleanup"]);
    expect(items.map(item => item.status)).toEqual(["success", "failed", "pending", "running"]);
    expect(items[2]!.dependsOn).toEqual(["service:A"]);
    expect(items[1]!.children!.map(item => item.id)).toEqual(["service:A:readiness"]);
    expect(items[2]!.children).toBeUndefined();
    expect(items[3]!.dependsOn).toBeUndefined();
    expect(items[3]!.relations).toBe("unknown");
    expect(renderToStaticMarkup(items[1]!.diagnostic)).toContain("Provider failed");
    expect(original).toEqual(before);
  });

  it("keeps completed history and interrupted observations without replay or a guessed duration", () => {
    const passed: ProjectStartupTestRun = { ...run(), nodes: [service("A", "passed"), service("B", "passed")],
      status: "passed", error: null, cleanupComplete: true, finishedAtMs: 500 };
    const items = startupTestProgressNodes(passed, false, locales["en-US"], (_id, text) => text);
    expect(items.every(item => item.status === "success")).toBe(true);
    expect(items.find(item => item.id === "readiness-recheck")?.dependsOn).toEqual(["service:A", "service:B"]);
    const interrupted = startupTestProgressNodes({ ...run(), nodes: [service("A", "running"), service("B", null)] }, false, locales["en-US"], () => null);
    expect(interrupted[1]!.status).toBe("pending");
    expect(interrupted[1]!.attention).toBe(locales["en-US"].workspaceTestUnsettled);
  });
});
