import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react/pure";
import type { WorkingCopy } from "./data";
import {
  setup,
  button,
  label,
  experiment,
  read,
  save,
  sendEdit,
  work,
  report,
  markdown,
  image,
  web,
  a,
  b,
  b2,
  adopt,
  chat,
  Board,
} from "./Experiments.fixture.test";

test("leaving the preview cannot release a workspace being edited", async () => {
  const board = await setup(experiment, true);
  await button(/Compare/).click();
  await mark("标题缩短");
  await button("发送").click();
  await expect.element(page.getByText("已发送 · 查看会话")).toBeVisible();
  await button("Lists").click();
  await expect.element(button("结束实验")).toBeDisabled();
  board.set({ ...experiment, revision: 6, workspace: { ...work, revision: 6 } });
  await board.refresh();
  await expect.element(button("结束实验")).toBeEnabled();
  expect(save).not.toHaveBeenCalled();
});

test("starts an experiment and saves its first page without publishing a material", async () => {
  const board = await setup(null, true);
  await button("新建实验").click();
  await label("实验名称").fill("Compare");
  board.set({ ...experiment, workspace: null, versions: [] });
  save.mockResolvedValueOnce("e");
  await button("开始").click();
  expect(save).toHaveBeenCalledWith({ kind: "startExperiment", space: "s", title: "Compare" });
  await button("创建工作区内容").click();
  await label("标题").fill("A");
  await label("入口内容").fill("<input>");
  board.set({ ...experiment, workspace: { ...work, title: "A", revision: 6 }, versions: [], revision: 6 });
  save.mockResolvedValueOnce("e");
  await button("保存到工作区").click();
  expect(save).toHaveBeenLastCalledWith({
    kind: "updateExperiment",
    experiment: "e",
    space: "s",
    revision: 5,
    title: "A",
    format: "web",
    entry: "index.html",
    files: [{ path: "index.html", content: "<input>" }],
  });
  await expect.element(button("提取成果")).toBeVisible();
  await expect.element(label("切换内容")).not.toBeInTheDocument();
  expect(save).toHaveBeenCalledTimes(2);
});

test("only explicit extraction adds an immutable reference and keeps the live workspace open", async () => {
  const board = await setup({ ...experiment, versions: [] });
  await button(/Compare/).click();
  const live = () => document.querySelector<HTMLIFrameElement>('iframe[title="B"]');
  await expect.poll(() => live()?.clientWidth).toBeGreaterThan(300);
  const before = live()!.contentWindow;
  board.set({ ...experiment, revision: 6, versions: [{ ...b, manifest: "live", snapshot: 6, final: true }] });
  save.mockResolvedValueOnce("b");
  await button("Extract artifact").click();
  expect(save).toHaveBeenCalledWith({ kind: "extractArtifact", experiment: "e", space: "s", revision: 5 });
  await expect.element(button("Saved to materials")).toBeDisabled();
  await expect.element(label("Switch content")).toHaveValue("e");
  expect(live()?.contentWindow === before).toBe(true);
  await label("Switch content").selectOptions("b");
  await expect.element(button("Edit")).not.toBeInTheDocument();
  await expect.element(button("Extract artifact")).not.toBeInTheDocument();
  await button("New change from original").click();
  expect(adopt).toHaveBeenCalledWith({ version: "b", manifest: "live" });
  await label("Switch content").selectOptions("e");
  await button("More actions").click();
  await expect.element(button("Edit")).toBeVisible();
  expect(live()?.contentWindow === before).toBe(true);
  await button("Lists").click();
  await page.getByRole("tab", { name: "Materials" }).click();
  await button(/B\s*Snapshot/).click();
  await expect.element(button("New change from original")).toBeVisible();
  expect(button("Edit").query()).toBeNull();
  expect(label("Switch content").query()).toBeNull();
  expect(button("Finish experiment").query()).toBeNull();
  expect(save).toHaveBeenCalledTimes(1);
});

test("keeps an edited report's original image and places new attachments relative to its nested entry", async () => {
  const documentWork: WorkingCopy = { ...work, kind: "document", title: report.title, entry: report.entry };
  const board = await setup({ ...experiment, workspace: documentWork });
  await button(/Compare/).click();
  await button("More actions").click();
  await button("Edit").click();
  await expect.element(label("Entry content")).toHaveValue(markdown.files[0]!.content);
  await label("Entry content").fill("Updated");
  await label("Link to material").selectOptions("a");
  const bytes = Uint8Array.from(atob(image.content), (char) => char.charCodeAt(0));
  await label("Insert image").upload(new File([bytes], "example.png", { type: "image/png" }));
  await expect.element(label("Entry content")).toHaveValue("Updated[A · V1](sdable-artifact:a)![](image-1.png)");
  save.mockResolvedValueOnce("e");
  board.set({ ...experiment, revision: 6, workspace: { ...documentWork, revision: 6 } });
  await button("Save to workspace").click();
  expect(save).toHaveBeenCalledWith({
    kind: "updateExperiment",
    space: "s",
    experiment: "e",
    title: "Findings",
    format: "document",
    revision: 5,
    entry: report.entry,
    files: [
      { path: report.entry, content: "Updated[A · V1](sdable-artifact:a)![](image-1.png)" },
      image,
      { ...image, path: "docs/image-1.png" },
    ],
  });
});

test("legacy snapshots are read-only and failed edits preserve the live package and its source", async () => {
  await setup();
  await button(/Compare/).click();
  await label("Switch content").selectOptions("B · V1");
  await expect
    .poll(() => document.querySelector('iframe[title="B · V1"]')?.checkVisibility({ visibilityProperty: true }))
    .toBe(true);
  const before = document.querySelector<HTMLIFrameElement>('iframe[title="B · V1"]')!;
  expect(before.getAttribute("sandbox")).toBe("allow-scripts");
  const size = [before.clientWidth, before.clientHeight];
  const frame = before.contentWindow;
  await label("Switch content").selectOptions("B · V2");
  await expect
    .poll(() => document.querySelector('iframe[title="B · V2"]')?.checkVisibility({ visibilityProperty: true }))
    .toBe(true);
  const after = document.querySelector<HTMLIFrameElement>('iframe[title="B · V2"]')!;
  expect([after.clientWidth, after.clientHeight]).toEqual(size);
  await label("Switch content").selectOptions("B · V1");
  expect(before.contentWindow === frame).toBe(true);
  expect(document.querySelectorAll("iframe").length).toBe(3);
  expect(button("Edit").query()).toBeNull();
  await label("Switch content").selectOptions("Workspace · B");
  await button("More actions").click();
  await button("Edit").click();
  await expect.element(label("Entry content")).toHaveValue("<input>");
  await label("Entry content").fill("<button>Save</button>");
  save.mockRejectedValueOnce(new Error("write failed"));
  await button("Save to workspace").click();
  await expect.element(page.getByRole("alert")).toBeVisible();
  await expect.element(label("Entry content")).toHaveValue("<button>Save</button>");
  expect(save).toHaveBeenLastCalledWith({
    kind: "updateExperiment",
    experiment: "e",
    space: "s",
    revision: 5,
    title: "B",
    format: "web",
    entry: "index.html",
    files: [{ path: "index.html", content: "<button>Save</button>" }, image],
    workspace: web.workspace,
  });
});

test("keeps each running page's own state across switches", async () => {
  await setup();
  await button(/Compare/).click();
  const content = `<script>
    let count = 0;
    addEventListener("message", event => {
      if (event.data === "increment") event.source.postMessage({ count: ++count }, "*");
    });
    parent.parent.postMessage("loaded", "*");
  </script>`;
  read.mockResolvedValue({ files: [{ path: "index.html", content }], workspace: [] });
  const loaded = new Set<MessageEventSource>();
  const values: number[] = [];
  const receive = (event: MessageEvent) => {
    if (event.data === "loaded" && event.source) loaded.add(event.source);
    if (event.data?.count && event.source && loaded.has(event.source)) values.push(event.data.count);
  };
  window.addEventListener("message", receive);
  try {
    for (const [name, count] of [
      ["B · V1", 1],
      ["B · V2", 2],
      ["B · V1", 2],
    ] as const) {
      await label("Switch content").selectOptions(name);
      await expect.poll(() => loaded.size).toBe(count);
      const iframe = document.querySelector<HTMLIFrameElement>('.experiment-preview[aria-hidden="false"] iframe')!;
      iframe.contentWindow!.frames[0]!.postMessage("increment", "*");
      await expect.poll(() => values.length).toBeGreaterThanOrEqual(count);
    }
    await expect.poll(() => values).toEqual([1, 1, 2]);
  } finally {
    window.removeEventListener("message", receive);
  }
});

test("protects retained and final versions and rejects an outdated finish selection", async () => {
  const updated = {
    ...experiment,
    revision: 7,
    versions: [a, { ...b, final: true }, b2, { ...report, retained: true }],
  };
  const board = await setup(updated);
  save.mockResolvedValue("e");
  await button("Finish experiment").click();
  for (const name of [/B · V1/, /Findings/]) {
    const check = page.getByRole("checkbox", { name });
    await expect.element(check).toBeDisabled();
    await expect.element(check).toBeChecked();
  }
  await page.getByRole("checkbox", { name: /B · V2/ }).click();
  board.set({ ...updated, revision: 8, versions: [...updated.versions, { ...b2, id: "b3", number: 3 }] });
  await board.refresh();
  await expect.element(button("Confirm finish")).toBeDisabled();
  await button("Cancel").click();
  await button("Finish experiment").click();
  await page.getByRole("checkbox", { name: /B · V2/ }).click();
  board.set({
    ...updated,
    revision: 9,
    finished: 15,
    workspace: null,
    versions: [
      { ...a, available: false },
      { ...b, final: true },
      { ...b2, retained: true },
      { ...report, retained: true },
    ],
  });
  await button("Confirm finish").click();
  await page.getByText("Past experiments").click();
  await button(/Compare/).click();
  await expect.element(page.getByRole("option", { name: "A · V1" })).toBeDisabled();
  await expect.element(button("Create workspace content")).not.toBeInTheDocument();
  await expect.element(button("Edit")).not.toBeInTheDocument();
  expect(save).toHaveBeenLastCalledWith({
    kind: "finishExperiment",
    space: "s",
    experiment: "e",
    revision: 8,
    keep: ["b2"],
  });
});

test("reopens a finished report with packaged images and distinguishes removed and retained links at narrow width", async () => {
  await setup(
    {
      ...experiment,
      workspace: null,
      finished: 10,
      versions: [{ ...a, available: false }, b, { ...report, retained: true }],
    },
    true,
    390,
  );
  await page.getByText(/历史实验/).click();
  await button(/Compare/).click();
  await expect.element(page.getByRole("img", { name: "Snapshot" })).toBeVisible();
  expect(document.querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64," + image.content);
  expect(document.querySelectorAll("img")).toHaveLength(1);
  await expect.element(page.getByText("(已移除)")).toBeVisible();
  expect(document.querySelector(".experiment")?.scrollWidth).toBe(390);
  await button("Open B").click();
  await expect
    .poll(() => document.querySelector('iframe[title="B · V1"]')?.checkVisibility({ visibilityProperty: true }))
    .toBe(true);
  expect(read).toHaveBeenCalledWith("read_exploration", {
    projectId: "p",
    query: { kind: "artifact", mode: "preview", space: "s", version: "b" },
  });
  expect(read).not.toHaveBeenCalledWith("read_exploration", {
    projectId: "p",
    query: { kind: "artifact", mode: "preview", space: "s", version: "a" },
  });
  expect(save).not.toHaveBeenCalled();
});

test("hands the exact final version to the change form even when a newer version is available", async () => {
  await setup({ ...experiment, versions: [{ ...b, manifest: "digest", final: true }, b2] });
  await button(/Compare/).click();
  await label("Switch content").selectOptions("B · V1");
  await button("New change from original").click();
  expect(adopt).toHaveBeenCalledWith({ version: "b", manifest: "digest" });
  await label("Switch content").selectOptions("B · V2");
  expect(button("New change from original").query()).toBeNull();
});

test("keeps the Space draft and the live page intact while enlarging a material", async () => {
  await setup(experiment, true);
  const input = label("记录内容");
  await input.fill("记下前面已经说好的事");
  await page.getByRole("tab", { name: "材料" }).click();
  expect(read.mock.calls.some(([, args]) => args.query.kind === "artifact")).toBe(false);
  await button(/^B\s*V2/).click();
  const frame = () => document.querySelector<HTMLIFrameElement>('iframe[title="B · V2"]')!;
  await expect.poll(() => frame()?.clientWidth).toBe(900);
  const original = frame().contentWindow;
  await button("沉浸模式").click();
  await expect.poll(() => frame().clientWidth).toBe(window.innerWidth);
  expect(frame().clientHeight).toBeGreaterThan(window.innerHeight - 60);
  await button("更多操作").click();
  await label("预览尺寸").selectOptions("1440 × 960");
  await expect.poll(() => frame().clientWidth).toBe(1440);
  expect(frame().clientHeight).toBe(960);
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => frame().clientWidth).toBe(900);
  expect(frame().contentWindow).toBe(original);
  expect(read.mock.calls.filter(([, args]) => args.query.kind === "artifact")).toHaveLength(1);
  await button("材料").click();
  await expect.element(page.getByRole("tab", { name: "材料" })).toHaveAttribute("aria-selected", "true");
  await expect.element(input).toHaveValue("记下前面已经说好的事");
  await button("记下").click();
  expect(save).toHaveBeenCalledWith({
    kind: "record",
    space: "s",
    category: "idea",
    text: "记下前面已经说好的事",
    replaces: null,
  });
});

test("switching to an exact report keeps immersive reading and does not fetch the editable workspace", async () => {
  await setup();
  await button(/Compare/).click();
  await label("Switch content").selectOptions("B · V1");
  await button("Immersive view").click();
  await button("More actions").click();
  await label("Switch content").selectOptions("Findings · V1");
  await expect.element(page.getByRole("heading", { name: "Results" })).toBeVisible();
  expect(document.querySelector("dialog:modal")?.clientWidth).toBe(window.innerWidth);
  expect(
    read.mock.calls
      .filter(([, args]) => args.query.kind === "artifact")
      .every(([, args]) => args.query.mode === "preview"),
  ).toBe(true);
  await button("Exit immersive view").click();
  expect(button("Edit").query()).toBeNull();
  expect(read.mock.calls.at(-1)?.[1].query.mode).toBe("preview");
});

test("the alternate action uses the existing conversation, then updates only the live preview", async () => {
  const original = {
    ...experiment,
    source: "s",
    workspace: { ...work, source: "publisher" },
    versions: [a, b, { ...b2, source: "publisher" }, report],
  };
  const board = await setup(original, true);
  {
    const fallback = read.getMockImplementation()!;
    read.mockImplementation((command, args) =>
      args.query.kind === "workspace"
        ? Promise.resolve({
            files: [
              {
                path: "index.html",
                content: `<style>body{min-height:100vh;margin:0;font:18px system-ui;color:#20272b;display:grid;place-items:center;background:#f5f6f7}section{background:white;padding:42px;width:428px}h2{margin:0 0 38px}label{display:flex;justify-content:space-between;align-items:center;padding:20px 0;border-top:1px solid #e4e7ea}input{float:right;accent-color:#0b706a;width:20px;height:20px}</style><section><h2>阅读偏好</h2><label>记住上次阅读位置<input type="checkbox" checked></label><label>翻页时显示进度<input type="checkbox" checked></label><label>自动进入专注模式<input type="checkbox"></label></section>`,
              },
            ],
            workspace: [],
          })
        : fallback(command, args),
    );
  }
  await button(/Compare/).click();
  await expect.poll(() => document.querySelector('iframe[title="B"]')?.clientWidth).toBeGreaterThan(350);
  await button("沉浸模式").click();
  await button("更多操作").click();
  await label("预览尺寸").selectOptions("1440 × 960");
  await button("标记画面").click();
  await page.getByRole("group", { name: "圈选画面" }).click();
  await label("标记说明").fill("记住阅读位置这一行，文字再小一点");
  expect(save).not.toHaveBeenCalled();
  expect(sendEdit).not.toHaveBeenCalled();
  await userEvent.keyboard("{Enter}");
  expect(sendEdit).not.toHaveBeenCalled();
  await button("其他发送方式").click();
  const alternate = page.getByRole("menuitem", { name: /让 Nova 处理/ });
  await expect.element(alternate).toBeVisible();
  if (import.meta.env.VITE_CAPTURE_EXPLORATION)
    await page.screenshot({ path: "../../../../../.test-results/experiment-split.png" });
  await userEvent.keyboard("{Escape}");
  await expect.element(alternate).not.toBeInTheDocument();
  await userEvent.dragAndDrop(
    document.querySelector(".preview-tools__grip")!,
    document.querySelector(".work-pair__main")!,
    {
      force: true,
      targetPosition: { x: 62, y: 189 },
    },
  );
  await expect.element(page.getByText("记住阅读位置这一行，文字再小一点")).toBeVisible();
  if (import.meta.env.VITE_CAPTURE_EXPLORATION)
    await page.screenshot({ path: "../../../../../.test-results/preview-moved.png" });
  expect(document.querySelector("dialog:modal")).not.toBeNull();
  expect(sendEdit).not.toHaveBeenCalled();
  await button("其他发送方式").click();
  await alternate.click();
  await expect.element(page.getByText("已发送 · 查看会话")).toBeVisible();
  expect(sendEdit).toHaveBeenCalledTimes(1);
  const [session, body, route] = sendEdit.mock.calls[0]!;
  expect(session).toBe("publisher");
  expect(body).toMatchObject({
    type: "annotation", mode: "edit",
    target: { experiment: "e", workspaceRevision: 5, revision: 5, entry: "index.html" },
    notes: [{ text: "记住阅读位置这一行，文字再小一点", screen: { width: 1440, height: 960 },
      locator: expect.stringContaining("scroll(0, 0)"), capture: { entry: "index.html" } }],
  });
  expect(route).toEqual({ kind: "conversation" });
  expect(JSON.stringify(body)).not.toContain("sdable_experiment_update");
  expect(save).not.toHaveBeenCalled();
  expect(chat).not.toHaveBeenCalled();
  board.set({ ...original, revision: 6, workspace: { ...work, revision: 6, source: "publisher" } });
  await board.refresh();
  await button("更多操作").click();
  await expect.element(label("切换内容")).toHaveValue("e");
  await expect.element(page.getByText("工作区已更新")).toBeVisible();
  expect(document.querySelector("dialog:modal")).not.toBeNull();
  await label("切换内容").selectOptions("B · V2");
  await button("更多操作").click();
  await expect.element(label("切换内容")).toHaveValue("b2");
  await button("退出沉浸").click();
});

test("a failed edit keeps the selection and the draft, and retry reuses the same request for an isolated session", async () => {
  await setup(experiment, true);
  await button(/Compare/).click();
  await button("标记画面").click();
  await page.getByRole("group", { name: "圈选画面" }).click();
  await label("标记说明").fill("字号大一点");
  await button("保存批注").click();
  sendEdit.mockResolvedValueOnce({ kind: "admission-failed", reason: "请连接 Agent" });
  await button("发送").click();
  await expect.element(page.getByText("请连接 Agent")).toBeVisible();
  await expect.element(page.getByText("字号大一点")).toBeVisible();
  await button("发送").click();
  await expect.element(page.getByText("已发送 · 查看会话")).toBeVisible();
  expect(sendEdit).toHaveBeenLastCalledWith(
    "s",
    expect.objectContaining({ notes: [expect.objectContaining({ text: "字号大一点" })] }),
    expect.objectContaining({ kind: "fresh", space: "s" }),
  );
  expect(sendEdit.mock.calls[0]![2].request).toBe(sendEdit.mock.calls[1]![2].request);
  expect(save).not.toHaveBeenCalled();
});

test("a workspace update does not pull readers away from a different artifact", async () => {
  const board = await setup();
  await button(/Compare/).click();
  await button("Immersive view").click();
  await button("Mark an area").click();
  await page.getByRole("group", { name: "Mark an area" }).click();
  await label("Annotation").fill("Reduce spacing");
  await button("Save annotation").click();
  await button("Send").click();
  await expect.element(page.getByText("Sent · View chat")).toBeVisible();
  await button("More actions").click();
  await label("Switch content").selectOptions("A · V1");
  await button("More actions").click();
  board.set({
    ...experiment,
    revision: 6,
    workspace: { ...work, title: "Refreshed", revision: 6, source: "temp" },
  });
  await board.refresh();
  await expect.poll(() => document.querySelector("option[value=e]")?.textContent).toContain("Refreshed");
  await expect.element(label("Switch content")).toHaveValue("a");
  expect(sendEdit).toHaveBeenCalledTimes(1);
  await button("Exit immersive view").click();
});

test("a newer base arriving while typing cannot turn the edit into a note or dispatch a stale request", async () => {
  const board = await setup(experiment, true);
  await button(/Compare/).click();
  await button("沉浸模式").click();
  await button("标记画面").click();
  await page.getByRole("group", { name: "圈选画面" }).click();
  await label("标记说明").fill("保留原话");
  board.set({
    ...experiment,
    revision: 6,
    workspace: { ...work, title: "Refreshed", revision: 6, source: "temp" },
  });
  await board.refresh();
  await button("更多操作").click();
  await expect.poll(() => document.querySelector("option[value=e]")?.textContent).toContain("Refreshed");
  await button("保存批注").click();
  await expect.element(page.getByRole("alert")).toHaveTextContent("工作区已更新，请重新圈选。");
  await expect.element(label("标记说明")).toHaveValue("保留原话");
  expect(sendEdit).not.toHaveBeenCalled();
  expect(save).not.toHaveBeenCalled();
  await button("退出沉浸").click();
});

test("a historical version only offers explicit notes and never dispatches an edit", async () => {
  await setup(experiment, true);
  await button(/Compare/).click();
  await label("切换内容").selectOptions("B · V1");
  await button("沉浸模式").click();
  await button("标记画面").click();
  await page.getByRole("group", { name: "圈选画面" }).click();
  await label("标记说明").fill("只留个备注");
  await button("记到公共记录").click();
  expect(save).toHaveBeenCalledWith(
    expect.objectContaining({ kind: "record", text: expect.stringContaining("只留个备注") }),
  );
  expect(sendEdit).not.toHaveBeenCalled();
  await button("退出沉浸").click();
});

test("imports a large local page into an empty workspace without pasting or publishing", async () => {
  const board = await setup({ ...experiment, workspace: null, versions: [] }, true);
  await button(/Compare/).click();
  await button("创建工作区内容").click();
  const html = "<h1>原型</h1><!--" + "x".repeat(10 * 1024 * 1024) + "-->";
  await label("导入文件").upload(new File([html], "v21.html", { type: "text/html" }));
  await expect.element(label("标题")).toHaveValue("v21");
  await expect.element(page.getByText("10.00 MiB")).toBeVisible();
  expect(label("入口内容").query()).toBeNull();
  expect(save).not.toHaveBeenCalled();
  board.set({ ...experiment, workspace: { ...work, revision: 6, title: "v21" }, revision: 6, versions: [] });
  save.mockResolvedValueOnce("e");
  await button("保存到工作区").click();
  await expect.element(button("提取成果")).toBeEnabled();
  expect(save).toHaveBeenCalledTimes(1);
  const action = save.mock.calls[0]![0];
  expect(action.kind === "updateExperiment" && action.files[0]?.content === html).toBe(true);
  expect(sendEdit).not.toHaveBeenCalled();
}, 30000);

test("an invalid import leaves the original form usable and Markdown infers its format", async () => {
  await setup({ ...experiment, workspace: null, versions: [] });
  await button(/Compare/).click();
  await button("Create workspace content").click();
  await label("Title").fill("My notes");
  await label("Import file").upload(new File([new Uint8Array([0xff])], "bad.html", { type: "text/html" }));
  await expect.element(page.getByRole("alert")).toBeVisible();
  await expect.element(button("Save to workspace")).toBeDisabled();
  await label("Import file").upload(new File(["# Notes"], "source.md", { type: "text/markdown" }));
  await expect.element(label("Format")).toHaveValue("document");
  await expect.element(label("Title")).toHaveValue("My notes");
  await button("Remove file").click();
  await label("Entry content").fill("New note");
  await expect.element(button("Save to workspace")).toBeEnabled();
  expect(label("Import file").query()).toBeNull();
  expect(save).not.toHaveBeenCalled();
});

test("one work surface goes from one to three different items and back with a single stable conversation", async () => {
  const first = { ...experiment, workspace: { ...work, title: "A" }, title: "列表方案", versions: [a] };
  const second = {
    ...experiment,
    id: "other",
    workspace: { ...work, id: "other", source: "publisher" },
    title: "卡片方案",
    versions: [{ ...b2, source: "publisher" }, report],
  };
  const quote = vi.fn();
  const open = vi.fn(async () => true);
  await setup(
    first,
    true,
    1220,
    {
      open,
      matches: (subject) => "session" in subject && subject.session === "s",
      title: "Nova",
      quote,
      render: () => <textarea aria-label="统一对话" />,
    },
    [second],
  );
  await page.viewport(1520, 930);
  await button(/列表方案/).click();
  await button("沉浸模式").click();
  const pages = () => document.querySelectorAll(".work-surface__item:not([hidden])");
  const frame = () => document.querySelector<HTMLIFrameElement>('iframe[title="A"]')!;
  await expect.poll(() => frame()?.clientWidth).toBeGreaterThan(1000);
  const original = frame().contentWindow!;
  const width = frame().clientWidth;
  const originalSize = width + " × " + frame().clientHeight;
  expect(pages()).toHaveLength(1);
  await button("打开对话 · Nova").click();
  await label("统一对话").fill("并排看看这两种取舍");
  await button("停靠").click();
  await label("添加到工作面").selectOptions("工作区 · B");
  await expect.poll(() => pages().length).toBe(2);
  const other = () => document.querySelector<HTMLIFrameElement>('iframe[title="B"]')!;
  await expect.poll(() => other()?.clientWidth).toBe(width);
  expect(frame().clientWidth).toBe(width);
  // Both frames resize when the conversation docks. Compare one layout pass.
  await expect.poll(() => other().getBoundingClientRect().left - frame().getBoundingClientRect().right).toBeGreaterThan(0);
  await button("更多操作").click();
  await label("预览尺寸").selectOptions("跟随窗口");
  await expect.poll(() => other().clientWidth).toBeLessThan(width / 2);
  expect(Math.abs(other().clientWidth - frame().clientWidth)).toBeLessThanOrEqual(1);
  await button("更多操作").click();
  await label("预览尺寸").selectOptions(originalSize);
  await expect.poll(() => other().clientWidth).toBe(width);
  await mark("只把卡片标题改小");
  await button("收起批注").click();
  await label("添加到工作面").selectOptions("Findings · V1");
  await expect.element(page.getByRole("heading", { name: "Results" })).toBeVisible();
  expect(pages()).toHaveLength(3);
  expect(document.querySelectorAll(".work-pair__panel")).toHaveLength(1);
  await expect.element(button("批注 · 1")).not.toBeInTheDocument();
  await button("引用到对话 · 卡片方案 · B").click();
  expect(quote.mock.calls.at(-1)?.[0]).toContain('"kind":"workspace"');
  expect(quote.mock.calls.at(-1)?.[0]).not.toContain("列表方案");
  await button("更多操作").click();
  await button("引用工作面").click();
  expect(quote).toHaveBeenCalledWith(expect.stringMatching(/列表方案[\s\S]*卡片方案[\s\S]*Findings/));
  expect(sendEdit).not.toHaveBeenCalled();
  await button("卡片方案 · B").click();
  await button("批注 · 1").click();
  await button("发送").click();
  await expect.element(page.getByText("已发送 · 查看会话")).toBeVisible();
  expect(sendEdit).toHaveBeenCalledTimes(1);
  expect(sendEdit.mock.calls[0]![0]).toBe("s");
  expect(sendEdit.mock.calls[0]![1].target.experiment).toBe("other");
  expect(sendEdit.mock.calls[0]![1].target.workspaceRevision).toBe(5);
  expect(sendEdit.mock.calls[0]![2].kind).toBe("fresh");
  await button("移出工作面 · 卡片方案 · B").click();
  await button("移出工作面 · 卡片方案 · Findings · V1").click();
  expect(pages()).toHaveLength(1);
  expect(frame().contentWindow === original).toBe(true);
  expect(frame().clientWidth).toBe(width);
  await expect.element(label("统一对话")).toHaveValue("并排看看这两种取舍");
  expect(open).toHaveBeenCalledTimes(1);
  expect(save).not.toHaveBeenCalled();
  await button("退出沉浸").click();
});

async function mark(text: string) {
  await button("标记画面").click();
  await page.getByRole("group", { name: "圈选画面" }).click();
  await label("标记说明").fill(text);
  await button("保存批注").click();
}

test("two live experiments can dispatch independently and the menu always goes back to the discussion", async () => {
  const first = { ...experiment, title: "列表方案", workspace: { ...work, title: "A", source: "temp" }, versions: [] };
  const second = { ...experiment, id: "other", title: "卡片方案", workspace: { ...work, id: "other" }, versions: [] };
  const board = await setup(first, true, 1024, null, [second]);
  sendEdit
    .mockResolvedValueOnce({ kind: "accepted", sessionId: "worker-a" })
    .mockResolvedValueOnce({ kind: "accepted", sessionId: "worker-b" });
  await button(/列表方案/).click();
  await button("沉浸模式").click();
  await mark("表头再小一点");
  await button("发送").click();
  await expect.element(button("标记画面")).toBeDisabled();
  await label("添加到工作面").selectOptions("工作区 · B");
  await mark("缩小卡片圆角");
  await button("发送").click();
  await expect.element(button("标记画面")).toBeDisabled();
  expect(sendEdit).toHaveBeenCalledTimes(2);
  expect(sendEdit.mock.calls.map(([session]) => session)).toEqual(["s", "s"]);
  expect(sendEdit.mock.calls.map(([, , route]) => route.kind)).toEqual(["fresh", "fresh"]);
  expect(sendEdit.mock.calls[0]![2].request).not.toBe(sendEdit.mock.calls[1]![2].request);
  expect(sendEdit.mock.calls[0]![1].target.experiment).toBe("e");
  expect(sendEdit.mock.calls[1]![1].target.experiment).toBe("other");
  board.set({ ...first, revision: 6, workspace: { ...first.workspace, revision: 6, source: "worker-a" } });
  await board.refresh();
  await button("列表方案 · A").click();
  await expect.element(page.getByText("工作区已更新")).toBeVisible();
  await mark("解释这个取舍");
  await button("其他发送方式").click();
  await page.getByRole("menuitem", { name: /让 Nova 处理/ }).click();
  expect(sendEdit).toHaveBeenLastCalledWith("s", expect.objectContaining({ notes: [expect.objectContaining({ text: "解释这个取舍" })] }), { kind: "conversation" });
  await button("卡片方案 · B").click();
  await expect.element(button("标记画面")).toBeDisabled();
  chat.mockResolvedValueOnce(undefined);
  await button("已发送 · 查看会话").click();
  expect(chat).toHaveBeenCalledWith("worker-b");
  await button("退出沉浸").click();
});

test("a saved annotation cannot be dispatched over a changed workspace", async () => {
  const board = await setup(experiment, true);
  await button(/Compare/).click();
  await mark("只改这个按钮");
  board.set({ ...experiment, revision: 6, workspace: { ...work, revision: 6 } });
  await board.refresh();
  await expect.element(page.getByText("工作区已更新，请核对并重新圈选。")).toBeVisible();
  expect(button("发送").query()).toBeNull();
  expect(button("其他发送方式").query()).toBeNull();
  await button("移除").click();
  expect(sendEdit).not.toHaveBeenCalled();
});

test("switching the work surface after connecting keeps the current conversation even for different publishers", async () => {
  const open = vi.fn(async () => true);
  await setup(
    { ...experiment, workspace: { ...work, source: "publisher" }, versions: [a, { ...b2, source: "publisher" }] },
    true,
    1024,
    {
      open,
      title: "Nova",
      matches: (subject) => "session" in subject && subject.session === "publisher",
      render: () => <textarea aria-label="讨论输入" />,
      quote: vi.fn(),
    },
  );
  await button(/Compare/).click();
  await button("沉浸模式").click();
  await button("打开对话 · Nova").click();
  await label("讨论输入").fill("先保留草稿");
  await button("更多操作").click();
  await label("切换内容").selectOptions("A · V1");
  await expect.element(label("讨论输入")).toHaveValue("先保留草稿");
  expect(open).toHaveBeenCalledTimes(1);
  expect(open).toHaveBeenCalledWith({ session: "publisher" }, expect.any(Function));
  await button("退出沉浸").click();
});

test("a full-length Markdown material keeps its place in a dedicated reader", async () => {
  const version = { ...report, title: "录音中断与草稿恢复", number: 3 };
  const example = { ...experiment, title: "中英文混说", versions: [version] };
  const note = [
    "# 第一次听写，什么时候替换输入框里的文字？",
    "录音开始时，光标前后的草稿都要保留。临时结果只出现在插入点，直到用户停止听写。",
    "## 中英文混说",
    "在 Preview 里打开 Settings，然后回到刚才的 Experiment。只有用户明确结束录音，才提交最后一句。",
    "## 录音中断",
    "1. 在已有草稿里开始听写。\n2. 切换到另一条会话。\n3. 回来检查已确认的内容和光标。",
    "## 草稿恢复",
    ...Array.from(
      { length: 10 },
      (_, i) => "### 样本 " + (i + 1) + "\n\n恢复后能继续编辑，原有草稿仍在，最近一次听写结果不会重复插入。",
    ),
  ].join("\n\n");
  read.mockImplementation((_cmd, { query }) =>
    Promise.resolve(
      query.kind === "artifact"
        ? { files: [{ path: version.entry, content: note }], workspace: [] }
        : { sessions: [], notes: [], consultations: [], experiments: [example] },
    ),
  );
  await page.viewport(1220, 800);
  await render(<Board zh width={940} revision={0} />);
  await page.getByRole("tab", { name: "材料" }).click();
  await button(/录音中断与草稿恢复/).click();
  await expect.element(page.getByRole("heading", { name: /第一次听写/ })).toBeVisible();
  const surface = document.querySelector<HTMLElement>(".experiment-preview")!;
  expect(surface.clientWidth).toBe(940);
  expect(surface.scrollHeight).toBeGreaterThan(surface.clientHeight);
  await button("沉浸模式").click();
  if (import.meta.env.VITE_CAPTURE_EXPLORATION)
    await page.screenshot({ path: "../../../../../.test-results/space-reader.png" });
  surface.scrollTop = 180;
  await button("退出沉浸").click();
  expect(surface.scrollTop).toBe(180);
});

test("a preview can quote into the linked chat or send a group of annotations once, without changing the page", async () => {
  const open = vi.fn(async () => true);
  const quote = vi.fn();
  await setup(experiment, true, 1024, {
    open,
    title: "Nova",
    matches: (subject) => "session" in subject && subject.session === "s",
    render: () => <textarea aria-label="Draft" />,
    quote,
  });
  await button(/Compare/).click();
  await button("沉浸模式").click();
  const frame = () => document.querySelector<HTMLIFrameElement>('iframe[title="B"]')!;
  await expect.poll(() => frame()?.clientWidth).toBeGreaterThan(900);
  const original = frame().contentWindow!;
  const width = frame().clientWidth;
  await button("标记画面").click();
  await page.getByRole("group", { name: "圈选画面" }).click();
  await label("标记说明").fill("按钮换成灰色");
  await button("打开对话 · Nova").click();
  await label("Draft").fill("未发草稿");
  await button("停靠").click();
  await button("加宽对话").click();
  await expect.element(label("标记说明")).toHaveValue("按钮换成灰色");
  await button("保存批注").click();
  expect(quote).not.toHaveBeenCalled();
  await button("引用").click();
  expect(quote.mock.calls[0]![0]).toMatchObject({ type: "annotation", mode: "quote", notes: [{ text: "按钮换成灰色" }] });
  await button("收起对话").click();
  await mark("正文大一点");
  await button("引用全部").click();
  await expect.element(label("Draft")).toHaveValue("未发草稿");
  expect(open).toHaveBeenCalledTimes(1);
  expect(quote.mock.calls.at(-1)?.[0]).toMatchObject({ mode: "quote", notes: [{ text: "按钮换成灰色" }, { text: "正文大一点" }] });
  expect(sendEdit).not.toHaveBeenCalled();
  expect(frame().clientWidth).toBe(width);
  expect(frame().contentWindow === original).toBe(true);
  await button("批注 · 2").click();
  await button("发送 2 处").click();
  await expect.element(page.getByText("已发送 · 查看会话")).toBeVisible();
  expect(sendEdit).toHaveBeenCalledTimes(1);
  expect(sendEdit.mock.calls[0]![1]).toMatchObject({ mode: "edit", notes: [{ text: "按钮换成灰色" }, { text: "正文大一点" }] });
  expect(save).not.toHaveBeenCalled();
  expect(chat).not.toHaveBeenCalled();
  expect(frame().contentWindow === original).toBe(true);
  await button("退出沉浸").click();
});

test("changing preview conversations cancels late reads and never carries annotations to another version", async () => {
  let finish!: (value: boolean) => void;
  let stillCurrent!: () => boolean;
  const quote = vi.fn();
  await setup(
    { ...experiment, workspace: { ...work, source: "publisher" }, versions: [a, { ...b2, source: "publisher" }] },
    true,
    1024,
    {
      open: async (_, current) => {
        stillCurrent = current;
        return new Promise<boolean>((resolve) => {
          finish = resolve;
        });
      },
      title: "Nova",
      matches: () => true,
      render: () => <textarea aria-label="Draft" />,
      quote,
    },
  );
  await button(/Compare/).click();
  await button("沉浸模式").click();
  await mark("只讨论 B 的字号");
  await button("引用").click();
  expect(stillCurrent()).toBe(true);
  await button("更多操作").click();
  await label("切换内容").selectOptions("A · V1");
  expect(stillCurrent()).toBe(false);
  finish(true);
  await expect.element(button("打开对话 · Nova")).toBeVisible();
  await expect.element(button("批注 · 1")).not.toBeInTheDocument();
  await button("更多操作").click();
  await label("切换内容").selectOptions("工作区 · B");
  await button("批注 · 1").click();
  await expect.element(page.getByText("只讨论 B 的字号")).toBeVisible();
  expect(quote).not.toHaveBeenCalled();
  expect(sendEdit).not.toHaveBeenCalled();
  await button("退出沉浸").click();
});
