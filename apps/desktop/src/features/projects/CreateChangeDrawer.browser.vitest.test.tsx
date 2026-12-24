import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import { CreateChangeDrawer } from "./CreateChangeDrawer";
import { emptyChangeCreationDraft, type ChangeCreationDraft } from "./changeCreationDraft";
import { attachOriginal, detachOriginal } from "./draftMaterials";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

const item = { version: "v1", manifest: "frozen" };
const version = {
  id: item.version,
  title: "主页调整",
  manifest: item.manifest,
  number: 1,
  kind: "web",
  available: true,
  final: true,
  entry: "index.html",
  created: 1798090980000,
};
const second = { ...version, id: "v2", number: 2, manifest: "second" };
const board = `<style>
body{font:22px sans-serif;background:#f4f6f8;color:#1b3034;margin:0;border-left:66px solid #13534f;height:100vh}
h1{font-size:32px;padding:30px 36px;background:white;margin:0}
main{display:flex;gap:26px;padding:32px}section{flex:1}
p{background:white;font-size:20px;padding:24px;border-radius:10px;border:1px solid #e3e6e8}
p::before{content:"";display:block;background:#78b8ad;width:55px;height:7px;margin-bottom:18px;border-radius:10px}
</style><h1>项目看板</h1><main>
<section>待处理<p>优化首页信息结构</p><p>补充状态说明</p><p>整理交互细节</p></section>
<section>进行中<p>调整卡片样式</p><p>完善筛选体验</p></section>
<section>已完成<p>更新导航层级</p><p>统一按钮间距</p></section></main>`;
vi.mock("../exploration/work", () => ({
  useWork: () => ({
    project: "p",
    index: { spaces: [] },
    catalog: { experimentSpaces: [], experiments: [{ versions: [version, second, { ...version, id: "v3", final: false }] }] },
  }),
}));
vi.mock("./ChangeContextChoices", () => ({ ChangeContextChoices: () => null }));
vi.mock("./ChangeServiceSelector", () => ({ NewChangeServiceSelector: () => null }));
vi.mock("../../lib/desktopInvoke", () => ({
  invoke: async (_: string, { query }: { query: { mode: string; version: string } }) =>
    query.mode === "metadata"
      ? query.version === "v2" ? second : version
      : { files: [{ path: "index.html", content: board }], workspace: [] },
}));

const cancel = vi.fn();
const create = vi.fn();
function Editor() {
  const [draft, set] = useState(emptyChangeCreationDraft);
  const patch = (fields: Partial<ChangeCreationDraft>) => set((d) => ({ ...d, ...fields }));
  return (
    <div style={{ height: "100vh" }}>
      <CreateChangeDrawer
        projectId="p"
        draft={draft}
        actions={{
          setTitle: (title) => patch({ title }),
          setDescription: (description) => patch({ description }),
          setOriginals: (draftOriginals) => patch({ draftOriginals }),
          setDestinationRef: (destinationRef) => patch({ destinationRef }),
          setContextChangeIds: vi.fn(),
          setPrincipleKeys: vi.fn(),
          setSelectedServiceIds: vi.fn(),
        }}
        zh
        t={locales["zh-CN"]}
        principles={[]}
        targetRefs={["HEAD", "main"]}
        defaultTargetRef="HEAD"
        saving={false}
        onCreate={() => create(draft)}
        onCancel={cancel}
      />
    </div>
  );
}
afterEach(async () => {
  await cleanup();
  vi.clearAllMocks();
});
const button = (name: string) => page.getByRole("button", { name, exact: true });

test("a pinned original only selects a version", () => {
  const first = attachOriginal(undefined, item);
  expect(attachOriginal(first, item)).toBe(first);
  const next = attachOriginal(first, { version: "v2", manifest: "new" });
  expect(next.map((r) => r.version)).toEqual(["v1", "v2"]);
  expect(detachOriginal(next, "v2")).toEqual(first);
  expect(detachOriginal(first, "v1")).toBeUndefined();
  expect(first).toEqual([item]);
});

test("add and remove an original without overwriting the description", async () => {
  await page.viewport(1180, 760);
  await render(<Editor />);
  await expect.element(button("创建变更")).toBeDisabled();
  await page.getByLabelText("标题").fill("界面调整");
  await expect.element(button("创建变更")).toBeEnabled();
  await page.getByRole("textbox", { name: "变更描述" }).fill("按照主页定稿调整界面，保留现有数据和操作逻辑。");
  await button("添加参考材料").click();
  await button("主页调整 · V1").click();
  expect(page.getByLabelText("交付结果").query()).toBeNull();
  await expect.element(page.getByRole("button", { name: /主页调整 定稿/ })).toBeVisible();
  await vi.waitFor(() => expect(document.querySelector(".change-thumbnail iframe")).not.toBeNull());
  await page.screenshot({ path: "../../../../../.test-results/create-change-composer.png" });
  await page.getByRole("button", { name: /主页调整 定稿/ }).click();
  await expect.element(page.getByRole("dialog")).toBeVisible();
  await userEvent.keyboard("{Escape}");
  expect(cancel).not.toHaveBeenCalled();
  await button("创建变更").click();
  expect(create).toHaveBeenCalledWith(expect.objectContaining({ draftOriginals: [item] }));
  await page.viewport(420, 700);
  expect(document.querySelector(".change-drawer__body")!.scrollWidth).toBeLessThanOrEqual(420);
  await button("移除参考材料 主页调整").click();
  await expect.element(page.getByRole("textbox", { name: "变更描述" })).toHaveValue("按照主页定稿调整界面，保留现有数据和操作逻辑。");
});

test("multiple selected originals generate no automatic commitments", async () => {
  await page.viewport(1060, 700);
  await render(<Editor />);
  await page.getByLabelText("标题").fill("核对主页与细节");
  await button("添加参考材料").click();
  await button("主页调整 · V1").click();
  await button("添加参考材料").click();
  await button("主页调整 · V2").click();
  await button("创建变更").click();
  expect(create).toHaveBeenCalledWith(expect.objectContaining({
    draftOriginals: [item, { version: "v2", manifest: "second" }],
  }));
  expect(create.mock.calls[0]?.[0]).not.toHaveProperty("delivery");
});
