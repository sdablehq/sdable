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
    await save.click();
    await expect.element(screen.getByText("sdable-schema-v1", { exact: true })).toBeVisible();
    expect(writes).toEqual([{ projectId: "project-test", schema: "sdable-schema-v1" }]);
  } finally {
    await cleanup();
    clearMocks();
  }
});
