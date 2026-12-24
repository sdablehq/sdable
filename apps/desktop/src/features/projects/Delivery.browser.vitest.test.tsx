import { PreviewConversation } from "../../components/preview/PreviewConversation";
import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import type { DeliveryDefinition } from "../../types/change";
import { OriginalView } from "./DeliveryRead";
import { PreviewBrowserPanel } from "./previewBrowser/PreviewBrowserPanel";
import { ReviewPoints } from "./ReviewPoints";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { ExecutionPreview } from "./ExecutionPreview";
import { locales } from "../../i18n/locales";
import type { AttemptServiceBinding } from "../../types/runtime";
import { DeliveryDiscussion } from "./DeliveryDiscussion";
import { DeliveryFields, validScope } from "./DeliveryFields";

const { read } = vi.hoisted(() => ({ read: vi.fn() }));
vi.mock("../../lib/desktopInvoke", () => ({ invoke: read }));

vi.mock("./previewBrowser/usePreviewBrowserSession", () => ({
  usePreviewBrowserSession: () => ({
    connection: "connected",
    invalidateInput: vi.fn(),
    inputGeneration: () => 1,
    view: {
      pageId: "example",
      viewRevision: 1,
      url: "about:blank",
      tabs: [],
      viewport: { width: 1440, height: 960 },
      frame: {
        mimeType: "image/png",
        data: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=",
      },
    },
  }),
}));
const button = (name: string) => page.getByRole("button", { name, exact: true });
const field = (name: string) => page.getByLabelText(name);
function Draft({ initial }: { initial?: DeliveryDefinition }) {
  const [value, update] = useState(initial);
  return (
    <>
      <DeliveryFields project="p" destination="main" zh value={value} update={update} />
      <button disabled={!validScope(value)}>保存</button>
      <output>{JSON.stringify(value)}</output>
    </>
  );
}

afterEach(async () => {
  await cleanup();
  vi.resetAllMocks();
});

test("a final original needs a scoped outcome, not a blanket promise to reproduce the whole thing", async () => {
  const item = { space: "s", version: "b", manifest: "pin" };
  const original = { title: "原稿", id: "b", number: 1, available: true, manifest: "pin" };
  read.mockResolvedValue(original);
  await render(<Draft initial={{ plan: "看板", materials: [item], requirements: [] }} />);
  await expect.element(page.getByRole("button", { name: /原稿 1.*V1/ })).toBeVisible();
  await expect.element(button("保存")).toBeDisabled();
  expect(read).toHaveBeenCalledWith("read_exploration", {
    projectId: "p",
    query: { kind: "artifact", mode: "metadata", space: "", version: "b" },
  });
  await button("添加验收项").click();
  await field("交付结果").fill("切入详情时隐藏看板操作");
  await button("添加验收场景").click();
  await expect.element(button("保存")).toBeDisabled();
  await field("验收场景").fill("点开草稿，首帧不显示搜索");
  await expect.element(button("保存")).toBeEnabled();
  await field("依据原稿 1").click();
  await expect.element(button("保存")).toBeDisabled();
  await field("依据原稿 1").click();
  const scope = JSON.parse(document.querySelector("output")!.textContent!);
  expect(scope.materials).toEqual([item]);
  expect(scope.requirements).toMatchObject([{ versions: ["b"], scenarios: ["点开草稿，首帧不显示搜索"] }]);
});

test("reading a project document retains the exact base and keeps edits local", async () => {
  read.mockResolvedValue("# 旧约定");
  await render(<Draft />);
  await button("提出规范修订").click();
  await expect.element(button("保存")).toBeDisabled();
  await field("项目文档路径").fill("docs/board.md");
  await button("读取原文").click();
  await expect.element(page.getByRole("textbox", { name: "项目规范修订建议" })).toHaveValue("# 旧约定");
  await page.getByRole("textbox", { name: "项目规范修订建议" }).fill("# 看板仅在总览提供搜索");
  expect(read).toHaveBeenCalledExactlyOnceWith("read_delivery_markdown", {
    projectId: "p",
    destinationRef: "main",
    path: "docs/board.md",
  });
  expect(JSON.parse(document.querySelector("output")!.textContent!).revision).toEqual({
    kind: "markdown",
    path: "docs/board.md",
    original: "# 旧约定",
    text: "# 看板仅在总览提供搜索",
  });
  read.mockResolvedValueOnce("# 更新后的约定");
  await page.getByText(/对照已提交的原文/).click();
  await button("重新读取原文，保留建议").click();
  await expect.element(page.getByText("# 更新后的约定", { exact: true })).toBeVisible();
  await expect.element(page.getByRole("textbox", { name: "项目规范修订建议" })).toHaveValue("# 看板仅在总览提供搜索");
});

test("the source discussion is off until the user opts in for this draft", async () => {
  const current = { source: "origin", title: "Navigation", enabled: false };
  read.mockResolvedValueOnce(current).mockResolvedValueOnce({ ...current, enabled: true });
  await render(<DeliveryDiscussion zh change={{ id: "c", projectId: "p", revision: 9 }} />);
  const toggle = page.getByRole("checkbox", { name: /让实施者参考开工前的讨论/ });
  await expect.element(toggle).not.toBeChecked();
  await toggle.click();
  await expect.element(toggle).toBeChecked();
  expect(read).toHaveBeenLastCalledWith("delivery_discussion", {
    projectId: "p",
    changeId: "c",
    revision: 9,
    source: "origin",
    enabled: true,
  });
});

test("switching between candidate and comparison preserves both working surfaces", async () => {
  const service: AttemptServiceBinding = {
    projectId: "P",
    changeId: "C",
    attemptId: "a",
    serviceId: "web",
    runtimeRevision: 1,
    runtimeBasisDigest: "m",
    runtimeInstanceName: "preview",
    worktreePath: "/project",
    state: "ready",
    observations: [],
    preview: { kind: "web", state: "ready", presentation: "embeddedWeb", capabilities: { expand: true } },
  };
  const toggle = button("对照与反馈");
  await render(
    <div style={{ width: "100%", height: "80vh" }}><ExecutionPreview
      services={[service]}
      selected={service}
      locale="zh-CN"
      t={locales["zh-CN"]}
      captures={[]}
      busy={false}
      presenting={false}
      onCapture={vi.fn()}
      onRefresh={vi.fn()}
      onService={vi.fn()}
      onPresent={vi.fn()}
      onDeleteCapture={vi.fn()}
      browser={() => <input aria-label="候选画面" />}
      comparison={<textarea aria-label="修改意见" />}
    /></div>,
  );
  await field("候选画面").fill("打开详情");
  expect(document.querySelector(".preview-tools__grip + .work-zoom")).toBeTruthy();
  await button("沉浸模式").click();
  expect(document.querySelector("dialog:modal")?.clientWidth).toEqual(window.innerWidth);
  await userEvent.keyboard("{Escape}");
  await expect.element(button("沉浸模式")).toBeVisible();
  expect(field("修改意见").query()).toBeNull();
  await toggle.click();
  await field("修改意见").fill("操作栏退场太迟");
  await button("画面").click();
  await expect.element(field("候选画面")).toHaveValue("打开详情");
  await toggle.click();
  await expect.element(field("修改意见")).toHaveValue("操作栏退场太迟");
});

test("opening an exact original gives it a full reader and returns on Escape", async () => {
  const item = { space: "s", version: "v", manifest: "m" };
  read
    .mockResolvedValueOnce({
      id: "v",
      manifest: "m",
      number: 2,
      title: "听写",
      entry: "notes.md",
      kind: "document",
      available: true,
    })
    .mockResolvedValueOnce({ files: [{ path: "notes.md", content: "# 试用记录" }], workspace: [] });
  await render(<OriginalView item={item} index={0} project="p" zh />);
  const original = button("原稿 1 · 听写 · V2");
  await original.click();
  await expect.element(page.getByRole("heading", { name: "试用记录" })).toBeVisible();
  expect(document.querySelector("dialog:modal")?.clientWidth).toBe(window.innerWidth);
  await userEvent.keyboard("{Escape}");
  await expect.element(original).toHaveAttribute("aria-expanded", "false");
  expect(document.querySelector("dialog:modal")).toBeNull();
});

test("web annotations stay scoped to one review until explicitly added to its editable points", async () => {
  const update = vi.fn();
  const quote = vi.fn();
  const service: AttemptServiceBinding = {
    projectId: "p",
    changeId: "c",
    attemptId: "a",
    serviceId: "reader",
    runtimeRevision: 1,
    runtimeBasisDigest: "basis",
    runtimeInstanceName: "preview",
    worktreePath: "/project",
    state: "ready",
    observations: [],
    preview: { kind: "web", state: "ready", presentation: "embeddedWeb", capabilities: { expand: true } },
  };
  const change = changeFixture({ id: "c", projectId: "p", stage: "Ready", requirementKeys: ["r1", "r2"] });
  await page.viewport(1160, 790);
  await render(
    <div style={{ height: 650, width: 960 }}>
      <PreviewConversation.Provider value={{
        title: "本次讨论",
        matches: subject => "change" in subject && subject.change === change.id,
        open: async subject => "change" in subject && subject.change === change.id,
        quote, render: () => <textarea aria-label="讨论草稿" />,
      }}>
        <ExecutionPreview
          changeId={change.id}
          reviewKey="candidate1"
          services={[service]}
          selected={service}
          locale="zh-CN"
          t={locales["zh-CN"]}
          captures={[]}
          busy={false}
          presenting={false}
          onCapture={vi.fn()}
          onPresent={vi.fn()}
          onDeleteCapture={vi.fn()}
          onService={vi.fn()}
          onRefresh={vi.fn()}
          browser={(visible) => (
            <PreviewBrowserPanel
              visible={visible}
              projectId="p"
              attemptId="a"
              serviceId="reader"
              locale="zh-CN"
              activityKnown
              automationBusy={false}
              takeoverPending={false}
            />
          )}
          comparison={
            <ReviewPoints
              change={change}
              zh
              basis={undefined}
              requirements={[]}
              value={[]}
              busy={false}
              update={update}
            />
          }
        />
      </PreviewConversation.Provider>
    </div>,
  );
  expect(document.querySelector(".preview-tools__grip + .work-zoom")).toBeTruthy();
  await button("沉浸模式").click();
  await button("标记修改位置").click();
  await page.getByRole("group", { name: "圈选画面" }).click();
  await field("标记说明").fill("这里少了返回箭头");
  await button("带到验收").click();
  await button("引用到对话").click();
  await expect.element(field("讨论草稿")).toBeVisible();
  expect(quote).toHaveBeenCalledWith(expect.stringContaining("这里少了返回箭头"));
  expect(update).not.toHaveBeenCalled();
  await expect.element(button("加入修改点")).toBeDisabled();
  await field("标记对应的验收项").selectOptions("验收项 2");
  await button("加入修改点").click();
  expect(update).toHaveBeenCalledWith([
    expect.objectContaining({
      requirement: "r2",
      scene: expect.stringMatching(/^reader · 1440 × 960/),
      comment: "这里少了返回箭头",
    }),
  ]);
  expect(button("加入修改点").query()).toBeNull();
  expect(read).not.toHaveBeenCalled();
  await button("退出沉浸").click();
});
