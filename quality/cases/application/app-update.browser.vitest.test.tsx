import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/app-update/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
const url = "http://fixture.test";
async function mount(search = "") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer, search);
}
test("checking discovers a version without downloading and download waits for a separate update action", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await expect
    .element(page.getByRole("button", { name: "检查更新", exact: true }))
    .toBeEnabled();
  await expect
    .poll(
      () => page.getByRole("button", { name: "下载更新", exact: false }).length,
    )
    .toBe(0);
  await page.getByRole("button", { name: "检查更新", exact: true }).click();
  await expect
    .element(page.getByText("发现新版本 1.2.3", { exact: false }))
    .toBeVisible();
  expect(
    await (window as any).calls
      .filter((call: any) => call.command !== "get_app_update")
      .map((call: any) => call.command),
  ).toEqual(["check_app_update"]);
  await page.getByRole("button", { name: "下载更新", exact: false }).click();
  await expect
    .element(page.getByRole("button", { name: "更新并重启", exact: false }))
    .toBeEnabled();
  const actions = await (window as any).calls
    .filter((call: any) => call.command !== "get_app_update")
    .map((call: any) => call.command);
  expect(actions).toEqual(["check_app_update", "download_app_update"]);
  await expect
    .element(page.getByRole("button", { name: "检查更新", exact: true }))
    .toBeEnabled();
  await expect
    .poll(
      () => page.getByRole("button", { name: "下载更新", exact: false }).length,
    )
    .toBe(0);
  await expect
    .poll(() => page.getByRole("alert", { exact: false }).length)
    .toBe(0);
});
test("cancelling the current activity review preserves the downloaded package", async () => {
  await mount(new URL(`${url}?mode=busy`, "http://fixture.test").search);
  await page.getByRole("button", { name: "更新并重启", exact: false }).click();
  await expect
    .poll(
      () =>
        (window as any).calls.filter(
          (call: any) => call.command === "cancel_app_update_confirmation",
        ).length,
    )
    .toBe(1);
  await expect
    .element(page.getByRole("button", { name: "更新并重启", exact: false }))
    .toBeEnabled();
  const calls = await (window as any).calls;
  expect(
    calls
      .filter((call: any) => call.command === "install_app_update")
      .map((call: any) => call.args.confirmation),
  ).toEqual([null]);
  expect(
    calls.find((call: any) => call.command === "plugin:dialog|message").args
      .message,
  ).toContain("2 个 Agent 回合");
  expect(
    calls.find((call: any) => call.command === "cancel_app_update_confirmation")
      .args.confirmation.scopeDigest,
  ).toBe("actual-scope");
  expect(
    calls.some((call: any) => call.command === "download_app_update"),
  ).toBe(false);
  await expect
    .poll(() => page.getByRole("alert", { exact: false }).length)
    .toBe(0);
});
test("reported update failure retains source diagnostics until Host reports recovery", async () => {
  await mount(new URL(`${url}?mode=failed`, "http://fixture.test").search);
  await flushSync(() =>
    vi
      .spyOn(navigator.clipboard, "writeText")
      .mockImplementation(async (text: string) => {
        (window as any).copiedError = text;
      }),
  );
  const diagnostic = page.getBySelector(".error-projection[role=alert]");
  await expect
    .element(diagnostic.getBySelector(".error-projection__code"))
    .toHaveTextContent("70042");
  await diagnostic
    .getByRole("button", { name: "复制报错信息", exact: false })
    .click();
  await expect
    .poll(() => JSON.parse((window as any).copiedError).diagnosticData)
    .toContain("1.2.3");
  await expect
    .poll(() => JSON.parse((window as any).copiedError).causes[0]?.message)
    .toContain("Update source was unreachable");
  await flushSync(() =>
    (() => {
      (window as any).currentUpdate.error = null;
      (window as any).currentUpdate.phase = "current";
      document.dispatchEvent(new Event("visibilitychange"));
    })(),
  );
  await expect.poll(() => diagnostic.length).toBe(0);
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(1);
});
test("new update failure uses global feedback while the source diagnosis stays available", async () => {
  await mount(new URL(`${url}?mode=merged`, "http://fixture.test").search);
  await expect
    .element(page.getByRole("button", { name: "下载更新", exact: false }))
    .toBeVisible();
  await page.getByRole("button", { name: "下载更新", exact: false }).click();
  const notification = page.getBySelector(".error-notification");
  const diagnostic = page.getBySelector(".error-projection[role=alert]");
  await expect.poll(() => notification.length).toBe(1);
  await expect.poll(() => diagnostic.length).toBe(1);
  await flushSync(() =>
    vi
      .spyOn(navigator.clipboard, "writeText")
      .mockImplementation(async (text: string) => {
        (window as any).copiedError = text;
      }),
  );
  await notification
    .getByRole("button", { name: "复制报错信息", exact: false })
    .click();
  await expect
    .poll(() => JSON.parse((window as any).copiedError).causes[0]?.message)
    .toBe("Polled update source detail");
  await expect
    .poll(() => (window as any).copiedError)
    .toContain("Local update action detail");
  expect(await JSON.parse((window as any).copiedError).errorId).toBe(
    "update-shared-occurrence-2026",
  );
  await notification
    .getByRole("button", { name: "关闭错误提示", exact: false })
    .click();
  await expect.poll(() => notification.length).toBe(0);
  await diagnostic
    .getByRole("button", { name: "复制报错信息", exact: false })
    .click();
  await expect
    .poll(() => JSON.parse((window as any).copiedError).causes[0]?.message)
    .toBe("Polled update source detail");
  expect(await JSON.parse((window as any).copiedError).errorId).toBe(
    "update-shared-occurrence-2026",
  );
});
test("no available update keeps checking available and hides download", async () => {
  await mount(new URL(`${url}?mode=current`, "http://fixture.test").search);
  const check = page.getByRole("button", { name: "检查更新", exact: true });
  await check.click();
  await expect
    .element(page.getByText("已是最新版本", { exact: false }))
    .toBeVisible();
  await expect.element(check).toBeEnabled();
  await expect
    .poll(
      () => page.getByRole("button", { name: "下载更新", exact: false }).length,
    )
    .toBe(0);
  await check.click();
  expect(
    await (window as any).calls.filter(
      (call: any) => call.command === "check_app_update",
    ).length,
  ).toBe(2);
  expect(
    await (window as any).calls.some(
      (call: any) => call.command === "download_app_update",
    ),
  ).toBe(false);
});
test("in-flight checking has a persistent busy action and cannot be submitted twice", async () => {
  await mount(new URL(`${url}?mode=checking`, "http://fixture.test").search);
  await page.getByRole("button", { name: "检查更新", exact: true }).click();
  await expect
    .element(page.getByRole("button", { name: "检查更新…", exact: true }))
    .toBeDisabled();
  await expect
    .poll(
      () => page.getByRole("button", { name: "下载更新", exact: false }).length,
    )
    .toBe(0);
  await flushSync(() => (window as any).finishCheck());
  await expect
    .element(page.getByRole("button", { name: "检查更新", exact: true }))
    .toBeEnabled();
  await expect
    .element(page.getByRole("button", { name: "下载更新", exact: false }))
    .toBeEnabled();
  expect(
    await (window as any).calls.filter(
      (call: any) => call.command === "check_app_update",
    ).length,
  ).toBe(1);
});
test("checking failure has its own diagnostics and can recover without downloading", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      (window as any).nextCheck = {
        phase: "failed",
        version: null,
        error: {
          code: 90116,
          message: "Check app update failed.",
          data: {
            errorId: "update-check-failed-2026",
            sources: [{ message: "Update source was unreachable" }],
          },
        },
      };
    })(),
  );
  const check = page.getByRole("button", { name: "检查更新", exact: true });
  await check.click();
  await expect
    .element(
      page.getBySelector(
        ".error-projection[role=alert] .error-projection__code",
      ),
    )
    .toHaveTextContent("90116");
  await expect.element(check).toBeEnabled();
  await expect
    .poll(
      () => page.getByRole("button", { name: "下载更新", exact: false }).length,
    )
    .toBe(0);
  await expect
    .poll(() => page.getByText("已是最新版本", { exact: false }).length)
    .toBe(0);
  await flushSync(() =>
    (() => {
      (window as any).nextCheck = {
        phase: "available",
        version: "1.2.4",
        error: null,
      };
    })(),
  );
  await check.click();
  await expect
    .element(page.getByText("发现新版本 1.2.4", { exact: false }))
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".error-projection[role=alert]").length)
    .toBe(0);
  await expect
    .element(page.getByRole("button", { name: "下载更新", exact: false }))
    .toBeEnabled();
  expect(
    await (window as any).calls.some(
      (call: any) => call.command === "download_app_update",
    ),
  ).toBe(false);
});
test("checking during a download preserves progress and never starts another download", async () => {
  await mount(new URL(`${url}?mode=downloading`, "http://fixture.test").search);
  const check = page.getByRole("button", { name: "检查更新", exact: true });
  await expect.element(check).toBeEnabled();
  await check.click();
  await expect.element(check).toBeEnabled();
  await expect
    .element(page.getByRole("progressbar", { name: "下载进度", exact: false }))
    .toBeVisible();
  await expect
    .element(page.getByRole("button", { name: "下载中", exact: false }))
    .toBeDisabled();
  expect(await (window as any).currentUpdate.phase).toBe("downloading");
  expect(
    await (window as any).calls
      .filter((call: any) => call.command !== "get_app_update")
      .map((call: any) => call.command),
  ).toEqual(["check_app_update"]);
});
test("rechecking a ready package retains installation and offers download only for a newer candidate", async () => {
  await mount(new URL(`${url}?mode=busy`, "http://fixture.test").search);
  const check = page.getByRole("button", { name: "检查更新", exact: true });
  await check.click();
  await expect
    .element(page.getByRole("button", { name: "更新并重启", exact: false }))
    .toBeEnabled();
  await expect
    .poll(
      () => page.getByRole("button", { name: "下载更新", exact: false }).length,
    )
    .toBe(0);
  await flushSync(() =>
    (() => {
      (window as any).nextCheck = {
        phase: "available",
        version: "1.2.4",
        error: null,
      };
    })(),
  );
  await check.click();
  await expect
    .element(page.getByRole("button", { name: "下载更新", exact: false }))
    .toBeEnabled();
  await expect
    .element(page.getByRole("button", { name: "更新并重启", exact: false }))
    .toBeEnabled();
  await expect
    .element(
      page.getByText("发现新版本 1.2.4 · 已下载 1.2.3", { exact: false }),
    )
    .toBeVisible();
  expect(
    await (window as any).calls.some(
      (call: any) => call.command === "download_app_update",
    ),
  ).toBe(false);
});
test("checking an uncertain installation preserves the restart recovery gate", async () => {
  await mount(new URL(`${url}?mode=uncertain`, "http://fixture.test").search);
  await page.getByRole("button", { name: "检查更新", exact: true }).click();
  await expect
    .element(page.getByRole("button", { name: "检查更新", exact: true }))
    .toBeEnabled();
  await expect
    .element(page.getByRole("button", { name: "重启并重新检测", exact: false }))
    .toBeEnabled();
  await expect
    .poll(
      () => page.getByRole("button", { name: "下载更新", exact: false }).length,
    )
    .toBe(0);
  expect(await (window as any).currentUpdate.phase).toBe(
    "installationUncertain",
  );
});
test("an idle installation does not show an empty stop confirmation", async () => {
  await mount(new URL(`${url}?mode=idle`, "http://fixture.test").search);
  await page.getByRole("button", { name: "更新并重启", exact: false }).click();
  await expect
    .element(page.getByRole("button", { name: "安装并重启…", exact: false }))
    .toBeDisabled();
  await expect
    .element(page.getByRole("button", { name: "检查更新", exact: true }))
    .toBeEnabled();
  expect(
    await (window as any).calls.some(
      (call: any) => call.command === "plugin:dialog|message",
    ),
  ).toBe(false);
});
test("changed activity is reviewed again with the new Host confirmation identity", async () => {
  await mount(
    new URL(`${url}?mode=scope-change`, "http://fixture.test").search,
  );
  await page.getByRole("button", { name: "更新并重启", exact: false }).click();
  await expect
    .element(page.getByRole("button", { name: "安装并重启…", exact: false }))
    .toBeDisabled();
  const calls = await (window as any).calls;
  expect(
    calls
      .filter((call: any) => call.command === "install_app_update")
      .map((call: any) => call.args.confirmation?.revision ?? null),
  ).toEqual([null, 1, 2]);
  const prompts = calls.filter(
    (call: any) => call.command === "plugin:dialog|message",
  );
  expect(prompts).toHaveLength(2);
  expect(prompts[0].args.message).toContain("2 个 Agent 回合");
  expect(prompts[1].args.message).toContain("3 个 Agent 回合");
});
test("a disabled updater explains the configuration and offers no update action", async () => {
  await mount(new URL(`${url}?mode=disabled`, "http://fixture.test").search);
  await expect
    .element(page.getByText("当前构建配置已禁用 App 更新。", { exact: true }))
    .toBeVisible();
  await expect
    .poll(() => page.getByRole("button", { exact: false }).length)
    .toBe(0);
  const commands = await (window as any).calls.map((call: any) => call.command);
  expect(commands.length).toBeGreaterThan(0);
  expect(new Set(commands)).toEqual(new Set(["get_app_update"]));
});

test("About persists the automatic check preference and shows localized notes without downloading", async () => {
  await mount();
  const toggle = page.getByRole("checkbox", { name: "自动检查更新" });
  await expect.element(toggle).toBeChecked();
  await toggle.click();
  await expect.element(toggle).not.toBeChecked();
  expect(localStorage.getItem("sdable.app.automaticUpdateChecks")).toBe("off");
  await page.getByRole("button", { name: "检查更新", exact: true }).click();
  await page.getByText("更新内容").click();
  await expect.element(page.getByText("随时下载更新包", { exact: false })).toBeVisible();
  expect(document.body.textContent).not.toContain("Download now");
  expect((window as any).calls.some((call: any) => call.command === "download_app_update")).toBe(false);
  await toggle.click();
});
