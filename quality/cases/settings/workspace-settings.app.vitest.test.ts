import { once } from "node:events";
import { beforeAll, afterAll, inject } from "vitest";
import { create, save } from "./fixtures/workspace-settings/actions";
import { registerWorkspaceStartupCases } from "./fixtures/workspace-settings/startup-cases";
import assert from "node:assert/strict";
import type { Layout } from "@jsonforms/core";
import { template } from "@sdable/service-runtime/configuration";
import { configurationDescriptor } from "@sdable/service-runtime/configuration-schema";
import type { WorkspaceFixtureInputs } from "./fixtures/workspace-settings/input";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
import { buildBrowserFixture } from "../../config/browser-fixture.ts";
import { createServer, type Server } from "node:http";
import {
  appearanceVariables,
  defaultAppearance,
  validateThemeColors,
  type ColorMode,
  type ThemeAppearance } from "../../../apps/desktop/src/preferences/appearance";
import {
  computedContrast,
  expectFlatInputFocus } from "../presentation/fixtures/appearance-assertions";
let server: Server;
let url: string;
beforeAll(async () => {
  const configs = {
    web: template("web"),
    backend: template("backend"),
    tauri: template("tauri") };
  Object.assign(configs.web, { opaqueSentinel: { keep: "top-level" } });
  Object.assign(configs.web.execution, { opaqueSentinel: "nested" });
  const descriptors = {
    web: configurationDescriptor("web"),
    tauri: configurationDescriptor("tauri") };
  const enumDescriptor = structuredClone(descriptors.web);
  Object.assign(enumDescriptor.schema.properties, {
    choice: { type: "integer", enum: [1, 2] } });
  enumDescriptor.schema.required.push("choice");
  assert(
    Array.isArray(enumDescriptor.uiSchema.elements),
    "The fixture root must be a layout",
  );
  const identity = enumDescriptor.uiSchema.elements[0] as Layout | undefined;
  assert(identity, "The configuration fixture must include its identity group");
  identity.elements.push({
    type: "Control",
    scope: "#/properties/choice",
    i18n: "service.choice" });
  for (const locale of ["zh-CN", "en-US"]) {
    const translations = enumDescriptor.translations[locale];
    assert(translations, "The fixture locale must be available");
    translations["service.choice.label"] =
      locale === "zh-CN" ? "枚举选择" : "Enum choice";
  }
  const inputs: WorkspaceFixtureInputs = {
    configs,
    descriptors,
    enumDescriptor };
  const css = inject("uiApplicationStyles");
  const bundle = await buildBrowserFixture(
    new URL("./fixtures/workspace-settings/entry.tsx", import.meta.url),
    {
      define: {
        "process.env.NODE_ENV": '"production"',
        __workspaceFixtureInputs: JSON.stringify(inputs) } },
  );
  server = createServer((_req, res) => {
    res.setHeader("content-type", "text/html");
    res.end(
      `<html><meta charset="utf-8"><style>${css}</style><div id="root" class="settings-frame__pane"></div><script type="module">${bundle}</script></html>`,
    );
  });
  await once(server.listen(0, "127.0.0.1"), "listening");
  url = `http://127.0.0.1:${(server.address() as any).port}`;
});
afterAll(() => server?.[Symbol.asyncDispose]());

test("Service deletion keeps cancel and delete together without a second close", async ({
  page }) => {
  await page.goto(url);
  await create(page, "backend");
  await save(page);
  await expect(page.locator(".service-dialog__status")).toHaveText(
    "配置已保存",
  );
  await page.locator(".service-dialog__delete").click();
  const confirmation = page.getByRole("dialog", { name: "删除这个 Service？" });
  await expect(
    confirmation.getByRole("button", { name: "关闭", exact: true }),
  ).toHaveCount(0);
  await expect(confirmation.locator(".confirmation-actions button")).toHaveText(
    ["取消", "删除"],
  );
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  expect(
    await page.evaluate(
      () =>
        (window as any).calls.filter(
          (call: any) => call.name === "delete_project_service",
        ).length,
    ),
  ).toBe(0);
  await expect(page.locator(".service-dialog")).toBeVisible();
});

test("Preview Bundle uninstall cancellation has one decision region and no mutation", async ({
  page }) => {
  await page.goto(url);
  await page.locator(".preview-bundle-row__entry").first().click();
  await page
    .locator(".preview-bundle-detail__actions")
    .getByRole("button", { name: "卸载", exact: true })
    .click();
  const confirmation = page.locator(
    ".preview-bundle-uninstall-dialog [role=dialog]",
  );
  await expect(
    confirmation.getByRole("button", { name: "关闭", exact: true }),
  ).toHaveCount(0);
  await expect(confirmation.locator(".confirmation-actions button")).toHaveText(
    ["取消", "卸载"],
  );
  await confirmation.getByRole("button", { name: "取消", exact: true }).click();
  await expect(confirmation).toHaveCount(0);
  expect(
    await page.evaluate(
      () =>
        (window as any).calls.filter(
          (call: any) => call.name === "uninstall_preview_bundle",
        ).length,
    ),
  ).toBe(0);
});

test("Bundle editor preserves opaque values, revision and user input across failed saves", async ({
  page, outputPath }) => {
  await page.goto(url);
  await create(page, "backend");
  const form = page.locator(".bundle-configuration-panel");
  await form.getByLabel("工作目录").fill("apps/server");
  await expect(form.getByLabel("执行环境")).toHaveCount(0);
  await form.getByLabel("准备命令").fill("nvm use; export READY=yes");
  await page.evaluate(() => {
    (window as any).failSave = true;
  });
  await save(page);
  await expect(page.locator(".error-notification")).toContainText(
    "revision conflict",
  );
  await expect(form.getByLabel("准备命令")).toHaveValue(
    "nvm use; export READY=yes",
  );
  await page.evaluate(() => {
    (window as any).failSave = false;
  });
  await save(page);
  await expect(page.locator(".workspace-graph__select")).toHaveCount(1);
  await save(page);
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as any).calls.filter(
            (c: any) => c.name === "save_project_service",
          ).length,
      ),
    )
    .toBe(3);
  const calls = await page.evaluate(() =>
    (window as any).calls.filter((c: any) => c.name === "save_project_service"),
  );
  expect(calls[2].args.expectedRevision).toBe(1);
  expect(calls[2].args.service.configuration.setup).toContain("nvm use");
  expect(calls[2].args.service.startCommand).toBeUndefined();
  expect(calls[2].args.service.configuration.workingDirectory).toBe(
    "apps/server",
  );
  expect(calls[2].args.service.configuration.opaqueSentinel).toEqual({
    keep: "top-level" });
  expect(calls[2].args.service.configuration.execution.opaqueSentinel).toBe(
    "nested",
  );
  await page.screenshot({ path: outputPath("bundle-service-editor.png") });
});

test("Saved identity survives refresh, defaults stay in dialog and dependency form is absent", async ({
  page }) => {
  await page.goto(url);
  await create(page, "backend");
  await page.evaluate(() => {
    (window as any).holdServiceSave = true;
  });
  await save(page);
  await page.waitForFunction(() => typeof (window as any).releaseServiceSave === "function");
  await page.evaluate(() => (window as any).releaseServiceSave());
  await expect(page.locator(".service-dialog__status")).toHaveText(
    "配置已保存",
  );
  await expect(
    page.getByRole("checkbox", { name: "backend", exact: true }),
  ).toHaveCount(0);
  await page.evaluate(() => {
    (window as any).failTargets = true;
  });
  await page.getByRole("checkbox", { name: "默认启用" }).click();
  await save(page);
  await expect(page.locator(".error-notification")).toContainText(
    "targets rejected",
  );
  await expect(page.getByRole("checkbox", { name: "默认启用" })).toBeChecked();
  await page.evaluate(() => {
    (window as any).failTargets = false;
  });
  await page.getByRole("checkbox", { name: "默认启用" }).check();
  await save(page);
  await expect(page.locator(".workspace-graph__default")).toHaveText(
    "默认启用",
  );
  await save(page);
  await expect(page.locator(".service-dialog__status")).toHaveText(
    "配置已保存",
  );
  expect(
    await page.evaluate(
      () =>
        (window as any).calls.filter(
          (c: any) => c.name === "save_project_service" && !c.args.serviceId,
        ).length,
    ),
  ).toBe(1);
  await page.getByRole("button", { name: "关闭", exact: true }).click();
  await expect(page.getByRole("checkbox", { name: "默认启用" })).toHaveCount(0);
});

test("declarative configuration never mounts executable Bundle content", async ({
  page }) => {
  await page.goto(url);
  await create(page, "tauri");
  await page.evaluate(() =>
    window.postMessage(
      { type: "save", token: "forged", configuration: { injected: true } },
      "*",
    ),
  );
  expect(
    await page.evaluate(
      () =>
        (window as any).calls.filter(
          (c: any) => c.name === "save_project_service",
        ).length,
    ),
  ).toBe(0);
  await expect(page.locator("iframe,script[srcdoc]")).toHaveCount(0);
  await page.getByRole("button", { name: "关闭", exact: true }).click();
  await expect(page.locator(".bundle-configuration-panel")).toHaveCount(0);
});

test("Old Bundle is an expected state and upgrade restores templates", async ({
  page }) => {
  await page.goto(url + "?bundle=1.1.12");
  await expect(page.getByRole("status")).toContainText("环境包版本不可用");
  expect(
    await page.evaluate(() =>
      (window as any).calls.some(
        (c: any) => c.name === "service_bundle_configuration",
      ),
    ),
  ).toBe(false);
  await page.locator(".workspace-graph__add").click();
  await page.getByRole("button", { name: "关闭", exact: true }).click();
  await page.getByRole("button", { name: "web 操作", exact: true }).click();
  await page.getByRole("menuitem", { name: "升级", exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as any).calls.filter(
            (c: any) => c.name === "upgrade_preview_bundle",
          ).length,
      ),
    )
    .toBe(1);
  await page.locator(".workspace-graph__add").click();
  await page.getByRole("radio", { name: "web", exact: true }).check();
  await expect(
    page.locator(".service-config__field--command textarea").last(),
  ).not.toHaveValue("");
});

test("Newer Bundle is not silently downgraded or loaded", async ({ page }) => {
  await page.goto(url + "?bundle=3.0.0");
  await expect(page.getByRole("status")).toContainText("环境包版本不可用");
  await page.locator(".workspace-graph__add").click();
  await expect(page.getByRole("radio")).toHaveCount(0);
  await expect(
    page.getByText("请先在预览组件中安装或升级 web / tauri。", { exact: true }),
  ).toBeVisible();
  await page.getByRole("button", { name: "关闭", exact: true }).click();
  await expect(page.locator(".preview-settings-panel__bundles")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(
    await page.evaluate(() =>
      (window as any).calls.filter((c: any) =>
        [
          "install_preview_bundle",
          "upgrade_preview_bundle",
          "service_bundle_configuration",
        ].includes(c.name),
      ),
    ),
  ).toEqual([]);
});

test("workspace services do not own machine bundles or native permissions", async ({
  page }) => {
  await page.goto(url);
  const workspace = page.locator(".workspace-settings");
  await expect(workspace.locator(".workspace-graph")).toBeVisible();
  await expect(
    workspace.locator(
      ".preview-settings-panel__bundles, .native-preview-permissions",
    ),
  ).toHaveCount(0);
  await expect(workspace.getByRole("tablist")).toHaveCount(0);
});

test("unified form keeps footer order, saves dotenv and preserves identity after default failure", async ({
  page, outputPath }) => {
  await page.goto(url);
  await create(page, "web");
  const footer = page.locator(".service-dialog__operations"),
    form = page.locator(".bundle-configuration-panel");
  await expect(
    page.getByRole("heading", { name: "服务配置", exact: true }),
  ).toBeVisible();
  await expect(
    page
      .locator(".service-dialog__destructive")
      .getByRole("button", { name: "删除", exact: true }),
  ).toBeDisabled();
  await expect(form.getByLabel("执行环境")).toHaveCount(0);
  await form.getByLabel("环境变量").fill("INVALID");
  await footer.getByRole("checkbox").check();
  await save(page);
  await expect(page.locator(".error-notification")).toContainText("KEY=VALUE");
  await expect(form.getByLabel("环境变量")).toHaveValue("INVALID");
  await form.getByLabel("环境变量").fill('FOO=bar\nTOKEN="a=b#c"');
  await page.evaluate(() => {
    (window as any).failTargets = true;
  });
  await save(page);
  await expect(page.locator(".error-notification")).toHaveText([
    /targets rejected/,
  ]);
  await page.evaluate(() => {
    (window as any).failTargets = false;
  });
  await save(page);
  await expect(page.locator(".service-dialog__status")).toHaveText(
    "配置已保存",
  );
  const calls = await page.evaluate(() =>
    (window as any).calls.filter((c: any) => c.name === "save_project_service"),
  );
  expect(calls.filter((c: any) => !c.args.serviceId)).toHaveLength(2);
  expect(calls.at(-1).args.service.configuration.environment).toBe(
    'FOO=bar\nTOKEN="a=b#c"',
  );
  const checkbox = await footer.getByRole("checkbox").boundingBox(),
    remove = await page
      .locator(".service-dialog__destructive")
      .getByRole("button", { name: "删除", exact: true })
      .boundingBox(),
    submit = await footer
      .getByRole("button", { name: "保存", exact: true })
      .boundingBox();
  expect(checkbox!.x).toBeLessThan(submit!.x);
  expect(remove!.y).toBeGreaterThan(submit!.y);
  expect(
    await page
      .locator(".service-dialog__destructive")
      .getByRole("button", { name: "删除", exact: true })
      .evaluate((el) => getComputedStyle(el).borderWidth),
  ).toBe("0px");
  await page.screenshot({ path: outputPath("service-unified-editor.png") });
  await page.getByRole("button", { name: "关闭", exact: true }).click();
  await page.locator(".workspace-graph__select").click();
  await expect(form.getByLabel("环境变量")).toHaveValue(
    'FOO=bar\nTOKEN="a=b#c"',
  );
  await page.getByRole("radio", { name: "tauri", exact: true }).check();
  await save(page);
  await expect(page.locator(".service-dialog__status")).toHaveText(
    "配置已保存",
  );
  expect(
    await page.evaluate(
      () =>
        (window as any).calls.filter(
          (c: any) => c.name === "save_project_service" && !c.args.serviceId,
        ).length,
    ),
  ).toBe(2);
});
test("only installed preview types are offered and stale editors are refused", async ({
  page }) => {
  await page.goto(url + "?webOnly");
  await create(page, "web");
  await expect(page.getByRole("radio")).toHaveCount(1);
  await page.goto(url + "?oldEditor");
  await page.locator(".workspace-graph__add").click();
  await expect(page.locator(".bundle-configuration-panel")).toHaveCount(0);
  await expect(page.getByRole("alert").first()).toContainText(
    "Unsupported service configuration",
  );
  await page.evaluate(() => {
    (window as any).descriptorRecovered = true;
  });
  await page.getByRole("button", { name: "重试", exact: true }).click();
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (window as any).calls.filter(
            (call: any) =>
              call.name === "service_bundle_configuration" &&
              call.args.action === "schema",
          ).length,
      ),
    )
    .toBe(2);
  await expect(page.locator(".bundle-configuration-panel")).toBeVisible();
});

for (const mode of ["light", "dark"] as const) {
  for (const variant of ["default", "custom"] as const) {
    test(`Host schema ${variant} ${mode} keeps real fields, errors and focus readable`, async ({
      page }) => {
      const custom: Record<ColorMode, ThemeAppearance> = {
        light: {
          accent: "#000000",
          background: "#f5f1e9",
          foreground: "#152331",
          contrast: 0 },
        dark: {
          accent: "#000000",
          background: "#15191e",
          foreground: "#eeeeee",
          contrast: 0 } };
      const appearance = defaultAppearance();
      if (variant === "custom") appearance[mode] = custom[mode];
      expect(validateThemeColors(appearance[mode], mode)).toBeNull();
      await page.goto(url + "?en");
      await page.evaluate(
        ({ mode, variables }) => {
          document.documentElement.dataset.theme = mode;
          for (const [key, value] of Object.entries(variables))
            document.documentElement.style.setProperty(key, value);
        },
        { mode, variables: appearanceVariables(appearance, mode) },
      );
      await page.locator(".workspace-graph__add").click();
      await page.getByRole("radio", { name: "tauri", exact: true }).check();
      const dialog = page.locator(".service-dialog"),
        form = dialog.locator(".bundle-configuration-panel");
      const setup = form.getByLabel("Setup command"),
        field = setup.locator("xpath=..");
      await expect(setup).toBeVisible();
      expect(await computedContrast(setup)).toBeGreaterThanOrEqual(4.5);
      await expectFlatInputFocus(setup);
      expect(await computedContrast(setup)).toBeGreaterThanOrEqual(4.5);
      expect(
        await computedContrast(field.locator(".service-config__label"), dialog),
      ).toBeGreaterThanOrEqual(4.5);
      const hint = form
        .locator(
          ".service-config__field small:not(.service-config__field-error)",
        )
        .first();
      await expect(hint).toBeVisible();
      expect(await computedContrast(hint, dialog)).toBeGreaterThanOrEqual(4.5);
      const save = dialog.getByRole("button", { name: "Save", exact: true });
      await save.focus();
      await page.keyboard.press("Shift+Tab");
      await page.keyboard.press("Tab");
      await expect(save).toBeFocused();
      expect(
        await save.evaluate((element) => element.matches(":focus-visible")),
      ).toBe(true);
      const buttonFocus = await save.evaluate((element) => {
        const css = getComputedStyle(element);
        return { style: css.outlineStyle, color: css.outlineColor };
      });
      expect(buttonFocus.style).not.toBe("none");
      expect(
        await computedContrast(save, dialog, "outlineColor"),
      ).toBeGreaterThanOrEqual(3);
      await form.getByLabel("Start command").fill("");
      await save.click();
      const error = form.locator(".service-config__field-error").first();
      await expect(error).toBeVisible();
      expect(await computedContrast(error, dialog)).toBeGreaterThanOrEqual(4.5);
    });
  }
}

test("Host schema form follows locale, dark appearance and font preferences", async ({
  page, outputPath }) => {
  await page.setViewportSize({ width: 1200, height: 900 });
  await page.goto(url + "?en");
  await page.evaluate(() => {
    document.documentElement.dataset.theme = "dark";
    document.documentElement.style.setProperty("--appearance-ui-size", "18px");
    document.documentElement.style.setProperty(
      "--appearance-code-size",
      "15px",
    );
    document.documentElement.style.setProperty(
      "--font-family-code",
      '"Courier New", monospace',
    );
  });
  await page.locator(".workspace-graph__add").click();
  await page.getByRole("radio", { name: "tauri", exact: true }).check();
  const dialog = page.locator(".service-dialog"),
    form = dialog.locator(".bundle-configuration-panel");
  await expect(form.getByLabel("Working directory")).toBeVisible();
  await expect(form.getByLabel("Image reference")).toHaveCount(0);
  await expect(form.getByLabel("Service port")).toHaveCount(0);
  await expect(form.getByLabel("Setup command")).toBeVisible();
  expect(
    await form.getByLabel("Setup command").evaluate((el) => ({
      font: getComputedStyle(el).fontFamily,
      size: getComputedStyle(el).fontSize })),
  ).toEqual({ font: '"Courier New", monospace', size: "15px" });
  await expect(
    dialog.getByRole("button", { name: "Save", exact: true }),
  ).toBeVisible();
  await dialog
    .locator(".service-dialog__scroll")
    .evaluate((el) => (el.scrollTop = 0));
  await dialog.screenshot({ path: outputPath("service-schema-en-dark.png") });
  expect(
    await form
      .locator(".service-config__label")
      .filter({ hasText: "Working directory" })
      .evaluate((el) => getComputedStyle(el).fontSize),
  ).toBe("18px");
  await form.getByLabel("Start command").fill("");
  await dialog.getByRole("button", { name: "Save", exact: true }).click();
  await expect(dialog.getByRole("alert").first()).toContainText(
    /Required|Invalid format|invalid configuration/i,
  );
  await expect(dialog.getByRole("alert").first()).toBeVisible();
  const errorBox = await dialog.getByRole("alert").first().boundingBox(),
    scrollBox = await dialog.locator(".service-dialog__scroll").boundingBox();
  expect(errorBox!.y).toBeGreaterThanOrEqual(scrollBox!.y);
  expect(errorBox!.y + errorBox!.height).toBeLessThanOrEqual(
    scrollBox!.y + scrollBox!.height,
  );
  await expect(form.getByLabel("Start command")).toHaveValue("");
});

test("required scalar enum begins unselected and saves its original type", async ({
  page }) => {
  await page.goto(url + "?enum");
  await create(page, "web");
  const choice = page
    .locator(".bundle-configuration-panel")
    .getByLabel("枚举选择");
  await expect(choice).toHaveValue("");
  await expectFlatInputFocus(choice);
  await save(page);
  await expect(
    page.locator(".service-config__validation-summary"),
  ).toBeVisible();
  expect(
    await page.evaluate(
      () =>
        (window as any).calls.filter(
          (call: any) => call.name === "save_project_service",
        ).length,
    ),
  ).toBe(0);
  await choice.selectOption("0");
  await save(page);
  await expect(page.locator(".service-dialog__status")).toHaveText(
    "配置已保存",
  );
  expect(
    await page.evaluate(
      () =>
        (window as any).calls.find(
          (call: any) => call.name === "save_project_service",
        )?.args.service.configuration.choice,
    ),
  ).toBe(1);
});

test("workspace renders loading before delayed data and retries failed reads", async ({
  page }) => {
  await page.goto(url + "?holdRead&readFailure");
  await expect(
    page.getByRole("status").filter({ hasText: "正在加载工作区设置" }),
  ).toBeVisible();
  await expect(page.locator(".workspace-graph")).toHaveCount(0);
  await page.waitForFunction(() => typeof (window as any).releaseServiceRead === "function");
  await page.evaluate(() => {
    (window as any).releaseServiceRead();
    delete (window as any).releaseServiceRead;
  });
  await expect(
    page
      .locator(".error-projection__summary")
      .filter({ hasText: "service read failed" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "重试", exact: true }).click();
  await expect(
    page.getByRole("status").filter({ hasText: "正在加载工作区设置" }),
  ).toBeVisible();
  await page.waitForFunction(() => typeof (window as any).releaseServiceRead === "function");
  await page.evaluate(() => (window as any).releaseServiceRead());
  await expect(page.locator(".workspace-graph")).toBeVisible();
  await expect(
    page
      .locator(".error-projection__summary")
      .filter({ hasText: "service read failed" }),
  ).toHaveCount(0);
});

test("dependency disconnect sends a relation intent without saving opaque configuration", async ({
  page }) => {
  await page.goto(url + "?dependency&brokenBundle");
  const edge = page.locator(".workspace-graph__edge");
  await expect(edge).toHaveCount(1);
  await page.evaluate(() => {
    (window as any).calls = [];
  });
  await edge.press("Enter");
  await expect(edge).toHaveCount(0);
  const calls = await page.evaluate(() => (window as any).calls);
  expect(
    calls.find(
      (call: any) => call.name === "disconnect_project_service_dependency",
    )?.args,
  ).toEqual({
    projectId: "p",
    serviceId: "web",
    dependencyServiceId: "backend",
    expectedRevision: 1 });
  expect(
    calls.filter((call: any) => call.name === "save_project_service"),
  ).toEqual([]);
});

test("configuration save sends only name Bundle identity and opaque configuration", async ({
  page }) => {
  await page.goto(url);
  await create(page, "web");
  await save(page);
  await expect(page.locator(".service-dialog__status")).toHaveText(
    "配置已保存",
  );
  const service = await page.evaluate(
    () =>
      (window as any).calls.find(
        (call: any) => call.name === "save_project_service",
      ).args.service,
  );
  expect(Object.keys(service).sort()).toEqual([
    "bundleId",
    "configuration",
    "name",
  ]);
});

registerWorkspaceStartupCases(() => url);
