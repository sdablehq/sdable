import "../../fixtures/browser/browser-component";
import { applicationStore } from "../../../apps/desktop/src/state/application/applicationStore";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { mountFixture } from "./fixtures/application-configuration/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
const url = "http://fixture.test";
async function mount(search = "") {
  applicationStore.setState(applicationStore.getInitialState(), true);
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  return mountFixture(fixtureContainer, search);
}
for (const environment of ["test", "production"]) {
  test(`${environment} shows the Host configuration without probing or offering mutations`, async () => {
    await mount(
      new URL(`${url}?environment=${environment}`, "http://fixture.test")
        .search,
    );
    const section = page.getByRole("region", {
      name: "应用配置",
      exact: false,
    });
    await expect
      .element(section)
      .toMatchTextContent(environment === "test" ? "测试" : "生产");
    await expect
      .element(section)
      .toMatchTextContent(
        environment === "test"
          ? "file:///local-delivery/tilt/catalog.json"
          : "https://delivery.example.invalid/tilt/catalog.json",
      );
    await expect
      .element(section)
      .toMatchTextContent(
        environment === "test"
          ? "当前构建配置已禁用 App 更新。"
          : "https://delivery.example.invalid/app/latest.json",
      );
    await expect
      .element(section)
      .toMatchTextContent("注入目录配置不等于已验证候选或历史安装出处。");
    await expect
      .poll(() => section.getBySelector("button, input, select").length)
      .toBe(0);
    expect(await (window as any).calls).toEqual([
      "get_application_configuration",
    ]);
  });
}
test("an unresolved projection stays unknown and a failed read remains visible", async () => {
  const firstView = await mount(
    new URL(`${url}?hold=1&locale=en-US`, "http://fixture.test").search,
  );
  const section = page.getByRole("region", {
    name: "Application configuration",
    exact: false,
  });
  await expect
    .poll(() => section.getByText("—", { exact: true }).length)
    .toBe(8);
  await expect
    .poll(() => section.getByText("Test", { exact: true }).length)
    .toBe(0);
  (window as any).releaseConfiguration(null);
  await expect.poll(() => (window as any).calls.length).toBe(1);
  await firstView.unmount();
  firstView.container.remove();
  await mount(
    new URL(`${url}?failure=1&locale=en-US`, "http://fixture.test").search,
  );
  await expect
    .poll(() => section.getByText("—", { exact: true }).length)
    .toBe(8);
  await expect
    .element(section.getByRole("alert", { exact: false }))
    .toBeVisible();
  expect(await (window as any).calls).toEqual([
    "get_application_configuration",
  ]);
});
