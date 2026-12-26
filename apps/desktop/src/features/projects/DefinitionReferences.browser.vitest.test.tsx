import { PreviewConversation } from "../../components/preview/PreviewConversation";
import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { DefinitionReferences, OriginalView } from "../definition/DefinitionReferences";
import { PreviewBrowserPanel } from "./previewBrowser/PreviewBrowserPanel";
import { DraftOriginals } from "./DraftOriginals";
import { ReviewPoints } from "./ReviewPoints";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { ExecutionPreview } from "./ExecutionPreview";
import { locales } from "../../i18n/locales";
import type { AttemptServiceBinding } from "../../types/runtime";

const { read } = vi.hoisted(() => ({ read: vi.fn() }));
vi.mock("../../state/workspace/useWorkspaceStore", () => ({ useUnsavedDraft: vi.fn() }));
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
afterEach(async () => {
  await cleanup();
  vi.resetAllMocks();
});

test("a reference shows the exact scope without a second plan editor", async () => {
  read.mockResolvedValue({ id: "b", title: "首页", number: 1, manifest: "pin", available: true });
  await render(<DefinitionReferences project="p" zh items={[{
    original: { version: "b", manifest: "pin" }, requirements: ["恢复列表滚动位置"],
  }]} />);
  await expect.element(page.getByText("恢复列表滚动位置")).toBeVisible();
  await expect.element(page.getByRole("button", { name: /原稿 1.*V1/ })).toBeVisible();
  expect(page.getByRole("textbox").query()).toBeNull();
});

test("a draft keeps unlinked originals editable beside its unsigned documents", async () => {
  read.mockResolvedValue({ id: "b", title: "首页", number: 1, manifest: "pin", available: true });
  const change = changeFixture({
    id: "c", projectId: "p", stage: "Draft", definitionFingerprint: null,
    definitionDocuments: { proposal: "P", design: "D", specs: [], tasks: "T" },
    draftOriginals: [{ version: "b", manifest: "pin" }],
  });
  const save = vi.fn();
  await render(<DraftOriginals change={change} zh editable busy={false} save={save} />);
  await button("编辑参考材料").click();
  await page.getByRole("button", { name: /移除/ }).click();
  await button("保存参考材料").click();
  expect(save).toHaveBeenCalledWith(change, [], expect.any(Function));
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
