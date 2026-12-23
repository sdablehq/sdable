import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { expect, test } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import { ProjectGovernanceSettingsPanel } from "./ProjectGovernanceSettingsPanel";

test("已退役的项目选择可读，显式选择正式 v1 后才保存", async () => {
  const t = locales["zh-CN"];
  const writes: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "read_project_openspec_governance") {
      return { mode: "sdable", schema: "sdable-schema-v3" };
    }
    if (command === "configure_project_openspec_schema") {
      writes.push(args);
      return { mode: "sdable", schema: "sdable-schema-v1" };
    }
    throw new Error(command);
  });
  try {
    const screen = await render(<ProjectGovernanceSettingsPanel projectId="project-test" t={t} />);
    await expect.element(screen.getByText("sdable-schema-v3", { exact: true })).toBeVisible();
    const save = screen.getByRole("button", { name: t.updateProjectSchema });
    await expect.element(save).toBeDisabled();
    expect(writes).toEqual([]);
    await screen.getByRole("combobox").selectOptions(screen.getByRole("option", { name: t.projectIntakeSchemaSdable }));
    const warning = t.projectSchemaSwitchWarning
      .replace("{current}", "sdable-schema-v3")
      .replace("{next}", "sdable-schema-v1");
    await expect.element(screen.getByText(warning, { exact: true })).toBeVisible();
    await save.click();
    await expect.element(screen.getByText("sdable-schema-v1", { exact: true })).toBeVisible();
    await expect.element(screen.getByText(warning, { exact: true })).not.toBeInTheDocument();
    expect(writes).toEqual([{ projectId: "project-test", schema: "sdable-schema-v1" }]);
  } finally {
    await cleanup();
    clearMocks();
  }
});

test("选择未变时不显示切换提醒", async () => {
  const t = locales["zh-CN"];
  mockIPC((command) => {
    if (command === "read_project_openspec_governance") {
      return { mode: "pure", schema: "spec-driven" };
    }
    throw new Error(command);
  });
  try {
    const screen = await render(<ProjectGovernanceSettingsPanel projectId="project-test" t={t} />);
    await expect.element(screen.getByText("spec-driven", { exact: true })).toBeVisible();
    const warning = t.projectSchemaSwitchWarning
      .replace("{current}", "spec-driven")
      .replace("{next}", "spec-driven");
    await expect.element(screen.getByText(warning, { exact: true })).not.toBeInTheDocument();
  } finally {
    await cleanup();
    clearMocks();
  }
});

test("外部方案 A 切换到 B 时显示双向提醒并保存新方案", async () => {
  const t = locales["zh-CN"];
  const writes: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "read_project_openspec_governance") {
      return { mode: "external", schema: "schema-a" };
    }
    if (command === "configure_project_openspec_schema") {
      writes.push(args);
      return { mode: "external", schema: "schema-b" };
    }
    throw new Error(command);
  });
  try {
    const screen = await render(<ProjectGovernanceSettingsPanel projectId="project-test" t={t} />);
    await expect.element(screen.getByText("schema-a", { exact: true })).toBeVisible();
    const input = screen.getByPlaceholder(t.projectIntakeExternalSchemaPlaceholder);
    await expect.element(input).toHaveValue("schema-a");
    await input.fill("schema-b");
    const warning = t.projectSchemaSwitchWarning
      .replace("{current}", "schema-a")
      .replace("{next}", "schema-b");
    await expect.element(screen.getByText(warning, { exact: true })).toBeVisible();
    await screen.getByRole("button", { name: t.updateProjectSchema }).click();
    await expect.element(screen.getByText("schema-b", { exact: true })).toBeVisible();
    await expect.element(screen.getByText(warning, { exact: true })).not.toBeInTheDocument();
    expect(writes).toEqual([{ projectId: "project-test", schema: "schema-b" }]);
  } finally {
    await cleanup();
    clearMocks();
  }
});
