import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { expect, test } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { useState } from "react";
import { locales } from "../../i18n/locales";
import { applicationStore } from "../../state/application/applicationStore";
import { projectEntryModelFixture } from "../../../../../quality/cases/application/fixtures/project-entry-model";
import { ProjectEntrySettings } from "./ProjectEntrySettings";
import type { ProjectEntryModel } from "./useProjectEntryModel";
import { SettingsDirectory, type SettingsSection } from "../settings/SettingsWorkspace";

const t = locales["zh-CN"];
const calls: string[] = [];
const runtime = {
  checks: [],
  node: { available: true, supported: true, command: "/fixture/node", version: "24.15.0", minimumVersion: "22.20.0", source: "automatic" as const, npm: { command: "/fixture/npm", version: "10.1.0" } },
  executionBasis: null,
  nodeCandidates: [{ available: true, supported: true, command: "/fixture/node", version: "24.15.0", minimumVersion: "22.20.0", source: "automatic" as const, npm: { command: "/fixture/npm", version: "10.1.0" } }],
  nodeSelection: "automatic" as const,
  cliAvailable: true,
  cliPath: "/fixture/openspec",
  cliVersion: "1.4.0",
};
const configuration = {
  environment: "production" as const,
  tiltCatalogUrl: "https://tilt.example",
  previewEnabled: true,
  previewCatalogUrl: "https://preview.example",
  updater: { enabled: false, endpoint: null, disabledReason: "构建禁用" },
  connectors: { catalogPackage: "@fixture/catalog", catalogTag: "latest", checkIntervalSeconds: 30, npmRegistry: "https://registry.example" },
};
const tilt = { checks: [], checked: false, id: "tilt" as const, name: "Tilt", sourceKind: "release" as const, group: "base" as const,
  installed: false, ready: false, updateAvailable: false, version: null, inUse: false, cleanupPending: false };
function installIPC() {
  mockIPC(async (command) => {
    calls.push(command);
    if (command === "read_project_openspec_governance") return { mode: "sdable", schema: "sdable-schema-v1" };
    if (command === "get_application_configuration") return configuration;
    if (command === "get_app_update") return { phase: "disabled", disabledReason: "构建禁用", version: null, downloaded: 0, total: null, error: null, confirmation: null, check: { phase: "idle", version: null, error: null } };
    if (command === "get_workspace_preparation") return { command: "" };
    if (command === "list_preview_bundles") return [];
    if (command === "list_tilt") return tilt;
    if (command === "get_dictation_model_status") return "installed";
    if (command === "manage_kata") return null;
    if (command === "manage_cua") return { id: "cua", version: "0.28.2", installed: false, ready: false, controlSupported: true };
    if (command === "list_project_services") return [];
    if (command === "get_project_runtime_targets") return ["HEAD", "main"];
    if (command === "plugin:app|version") return "1.2.3";
    throw new Error(`Unexpected ${command}`);
  });
}
function makeModel(previewEnabled: boolean) {
  const flat = projectEntryModelFixture({
    locale: "zh-CN",
    t,
    selectedProject: { id: "project-test", name: "Project Test", sourcePath: "/source/project-test", sdablePath: "/source/project-test/.sdable", managementPath: "/managed/project-test", gitStatus: "existing", available: true },
    targetRefOptions: ["HEAD", "main"],
    runtime,
    runtimeRefreshing: false,
    runtimeBusy: false,
    runtimeSettingsError: null,
    runtimeHistorical: false,
  });
  return { ...flat, application: flat, project: flat, previewEnabled } as unknown as ProjectEntryModel;
}
function Harness({ previewEnabled }: { previewEnabled: boolean }) {
  const [section, setSection] = useState<SettingsSection>("general");
  const model = makeModel(previewEnabled);
  return <>
    <SettingsDirectory t={t} section={section} previewEnabled={previewEnabled} onSectionChange={setSection} />
    <ProjectEntrySettings open section={section} previewEnabled={previewEnabled} model={model}
    agentActions={{} as never}
    lifecycleActions={{ refreshPreviewRuntime: async () => {} } as never}
    projectActions={{ refreshNodeRuntime: async () => {}, changeNodeRuntime: async () => {}, pickNodeRuntime: async () => {} } as never}
    agentSettingsTarget={undefined} serviceAssistantRevision={0} onSectionChange={setSection} /></>;
}

test("设置分区可读取通用、外观、工作区、运行时与关于，并隐藏未启用的预览", async () => {
  applicationStore.setState(applicationStore.getInitialState(), true);
  calls.length = 0;
  installIPC();
  try {
    const screen = await render(<Harness previewEnabled={false} />);
    await expect.element(screen.getByText("sdable-schema-v1", { exact: true })).toBeVisible();
    await expect.element(screen.getByRole("button", { name: t.settingsPreview, exact: true })).not.toBeInTheDocument();
    const beforeTabs = calls.length;
    await screen.getByRole("button", { name: t.settingsAppearance, exact: true }).click();
    await expect.element(screen.getByRole("button", { name: t.settingsAppearance, exact: true })).toHaveAttribute("aria-current", "page");
    expect(calls.slice(beforeTabs)).toEqual([]);
    expect(document.querySelector(".settings-pane--appearance .appearance-settings")).not.toBeNull();
    expect(document.querySelectorAll(".settings-pane--appearance input[type=color], .settings-pane--appearance select").length).toBeGreaterThan(0);
    const beforeWorkspace = calls.length;
    await screen.getByRole("button", { name: t.environmentTitle, exact: true }).click();
    await expect.element(screen.getByRole("heading", { name: t.workspacePreparationTitle, exact: true })).toBeVisible();
    await expect.poll(() => calls.includes("get_workspace_preparation")).toBe(true);
    await screen.getByRole("button", { name: t.settingsRuntime, exact: true }).click();
    await expect.element(screen.getByRole("heading", { name: t.nodeRuntimeTitle, exact: true })).toBeVisible();
    await expect.element(screen.getByRole("heading", { name: t.baseComponentsTitle })).toBeVisible();
    await expect.element(screen.getByText(t.cuaDescription)).toBeVisible();
    expect(calls).toContain("list_tilt");
    expect(calls).toContain("manage_cua");
    await expect.element(screen.getByText(t.voiceInstalled)).toBeVisible();
    expect(calls).toContain("get_dictation_model_status");
    expect(calls).not.toContain("start_dictation");
    expect(calls).not.toContain("list_preview_bundles");
    await expect.element(screen.getByText("v24.15.0", { exact: true })).toBeVisible();
    await expect.element(screen.getByText("1.4.0", { exact: true })).toBeVisible();
    await screen.getByRole("button", { name: t.about, exact: true }).click();
    await expect.element(screen.getByText("应用配置", { exact: true })).toBeVisible();
    await expect.element(screen.getByText("@fixture/catalog", { exact: true })).toBeVisible();
    await expect.element(screen.getByText("1.2.3", { exact: true })).toBeVisible();
    await expect.element(screen.getByText("重新运行配置向导", { exact: true })).not.toBeInTheDocument();
    expect(calls.slice(beforeWorkspace)).toEqual(expect.arrayContaining(["get_workspace_preparation", "get_application_configuration", "get_app_update"]));
  } finally {
    await cleanup();
    clearMocks();
  }
});

test("启用预览时工作区读取预览运行时且预览分区可进入", async () => {
  applicationStore.setState(applicationStore.getInitialState(), true);
  calls.length = 0;
  installIPC();
  try {
    const screen = await render(<Harness previewEnabled />);
    await screen.getByRole("button", { name: t.settingsPreview, exact: true }).click();
    await expect.element(screen.getByRole("region", { name: t.previewBundlesTitle, exact: true })).toBeVisible();
    await expect.element(screen.getByRole("button", { name: t.settingsPreview, exact: true })).toHaveAttribute("aria-current", "page");
    expect(calls).toContain("list_preview_bundles");
    expect(calls).not.toContain("list_tilt");
    expect(calls).not.toContain("manage_cua");
    await screen.getByRole("button", { name: t.environmentTitle, exact: true }).click();
    await expect.poll(() => calls.includes("list_project_services") && calls.includes("get_project_runtime_targets")).toBe(true);
    await expect.element(screen.getByRole("button", { name: t.environmentTitle, exact: true })).toHaveAttribute("aria-current", "page");
  } finally {
    await cleanup();
    clearMocks();
  }
});
