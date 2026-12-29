import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { page, userEvent } from "vitest/browser";
import { ProjectResources, ResourceSummary } from "./ProjectResources";

afterEach(async () => {
  await cleanup();
  clearMocks();
});
const file = { path: "图形 1.bin", size: 8192, state: "pointer", oid: "a".repeat(64), available: false };
const inventory = {
  commit: "c".repeat(40),
  remote: "https://example.test/team/project",
  files: [file, { ...file, path: "图形 2.bin" }],
  changed: 3,
  history: [],
};
test("starting requires explicit consent, deduplicates content and resumes exactly once", async () => {
  const ready = vi.fn(),
    blocked = vi.fn();
  const calls: string[] = [];
  mockIPC(async (command, args) => {
    if (command !== "project_resources") throw new Error(command);
    const request = (args as { request: { action: string; commit: string; remote: string } }).request;
    calls.push(request.action);
    if (request.action === "list") return inventory;
    expect(request.commit).toBe(inventory.commit);
    expect(request.remote).toBe(inventory.remote);
    return { ...inventory, files: inventory.files.map((item) => ({ ...item, available: true })) };
  });
  const screen = await render(
    <ProjectResources projectId="p" locale="zh-CN" preparing commit={inventory.commit} onReady={ready} onBlocked={blocked} />,
  );
  const button = screen.getByRole("button", { name: "下载缺少的文件" });
  await button.click();
  await expect.element(screen.getByText(inventory.remote)).toBeVisible();
  await screen.getByRole("button", { name: "取消" }).click();
  expect(calls).toEqual(["list"]);
  expect(blocked).toHaveBeenLastCalledWith(true);
  await button.click();
  await screen.getByRole("button", { name: "下载并继续" }).click();
  await expect.poll(() => ready.mock.calls.length).toBe(1);
  expect(calls).toEqual(["list", "download"]);
  expect(blocked).toHaveBeenLastCalledWith(false);
});
test("existing workspace must fill the placeholder before resuming", async () => {
  const blocked = vi.fn(),
    ready = vi.fn();
  mockIPC(async (_, args) => ({
    ...inventory,
    files: [
      { ...file, available: true, state: (args as { request: { action: string } }).request.action === "fill" ? "ready" : "pointer" },
    ],
  }));
  const screen = await render(
    <ProjectResources projectId="p" locale="zh-CN" changeId="work" revision={1} preparing onReady={ready} onBlocked={blocked} />,
  );
  await screen.getByRole("button", { name: "填充到工作区" }).click();
  expect(blocked).toHaveBeenLastCalledWith(true);
  await screen.getByRole("button", { name: "确认" }).click();
  await expect.poll(() => blocked.mock.calls.at(-1)?.[0]).toBe(false);
  expect(ready).not.toHaveBeenCalled();
});
test("review summary opens by keyboard, pins and restores focus on escape", async () => {
  mockIPC(async () => inventory);
  const screen = await render(<ResourceSummary projectId="p" changeId="x" revision={1} locale="zh-CN" />);
  const button = screen.getByRole("button", { name: /修改了 3 个文件/ });
  await expect.element(button).toBeVisible();
  (button.element() as HTMLButtonElement).focus();
  await userEvent.keyboard("{Enter}");
  await expect.element(screen.getByRole("region")).toBeVisible();
  await userEvent.keyboard("{Escape}");
  await expect.element(button).toHaveFocus();
  await expect.element(screen.getByRole("region")).not.toBeInTheDocument();
});
test("historical choice pins the content and current target in a new draft", async () => {
  const old = "b".repeat(40);
  const commands: string[] = [];
  let restore: unknown;
  mockIPC(async (command, args) => {
    commands.push(command);
    if (command === "create_change") {
      restore = (args as { restoration: unknown }).restoration;
      return { title: "恢复测试" };
    }
    const req = (args as { request: { commit?: string } }).request;
    return {
      ...inventory,
      history: [inventory.commit, old],
      commit: req.commit ?? inventory.commit,
      files: [{ ...file, available: true, state: "stored" }],
    };
  });
  const screen = await render(<ProjectResources projectId="p" locale="zh-CN" />);
  await screen.getByRole("combobox").selectOptions(old);
  await screen.getByRole("button", { name: "以新变更恢复" }).click();
  expect(commands).toEqual(["project_resources", "project_resources"]);
  await screen.getByRole("button", { name: "确认" }).click();
  await expect.poll(() => restore).toEqual({ path: file.path, commit: old, oid: file.oid, target: inventory.commit });
  expect(commands.at(-1)).toBe("create_change");
});
test("selecting multiple versions retains the exact upload scope and never pushes refs", async () => {
  const old = "b".repeat(40);
  const uploads: string[] = [];
  mockIPC(async (_, args) => {
    const req = (args as { request: { action: string; commit?: string; oid?: string } }).request;
    if (req.action === "upload") uploads.push(req.commit!);
    return {
      ...inventory,
      history: [inventory.commit, old],
      commit: req.commit ?? inventory.commit,
      files: [{ ...file, oid: req.commit === old ? "d".repeat(64) : file.oid, available: true, state: "stored" }],
    };
  });
  const screen = await render(<ProjectResources projectId="p" locale="zh-CN" />);
  await screen.getByRole("checkbox").click();
  await screen.getByRole("combobox").selectOptions(old);
  await expect.element(screen.getByRole("button", { name: "以新变更恢复" })).toBeVisible();
  await screen.getByRole("checkbox").click();
  await screen.getByRole("button", { name: "上传所选版本 (2)" }).click();
  expect(uploads).toEqual([]);
  await screen.getByRole("button", { name: "确认" }).click();
  await expect.poll(() => uploads).toEqual([inventory.commit, old]);
});
test("cancelling before a late download completion never resumes or starts another transfer", async () => {
  const ready = vi.fn();
  const calls: string[] = [];
  let finish = () => {};
  mockIPC(async (_, args) => {
    const req = (args as { request: { action: string } }).request;
    calls.push(req.action);
    if (req.action === "cancel") {
      finish();
      return null;
    }
    if (req.action === "download") {
      await new Promise<void>((resolve) => {
        finish = resolve;
      });
      return { ...inventory, files: [] };
    }
    return { ...inventory, files: [file, { ...file, path: "other.bin", oid: "0".repeat(64) }] };
  });
  const screen = await render(<ProjectResources projectId="p" locale="zh-CN" preparing commit={inventory.commit} onReady={ready} />);
  await screen.getByRole("button", { name: "下载缺少的文件" }).click();
  await screen.getByRole("button", { name: "下载并继续" }).click();
  await screen.getByRole("button", { name: "停止传输" }).click();
  await expect.poll(() => calls).toEqual(["list", "download", "cancel", "list"]);
  expect(ready).not.toHaveBeenCalled();
});

test("resuming an edited workspace does not require a missing historical copy", async () => {
  const blocked = vi.fn();
  mockIPC(async () => ({
    ...inventory,
    files: [
      { ...file, state: "edited" },
      { ...file, path: "deleted.bin", state: "deleted" },
    ],
  }));
  await render(<ProjectResources projectId="p" changeId="work" revision={1} locale="zh-CN" preparing onBlocked={blocked} />);
  await expect.poll(() => blocked.mock.calls.at(-1)?.[0]).toBe(false);
  expect(document.querySelector(".project-resources")).toBeNull();
});

test("switching projects cancels the previous consent and ignores late completion", async () => {
  let complete = () => {};
  const resumed = vi.fn();
  const calls: string[] = [];
  mockIPC(async (_, args) => {
    const { projectId, request } = args as { projectId: string; request: { action: string } };
    calls.push(projectId + "/" + request.action);
    if (request.action === "cancel") return null;
    if (request.action === "download") {
      await new Promise<void>((resolve) => {
        complete = resolve;
      });
      return { ...inventory, files: [] };
    }
    if (projectId === "next") return { ...inventory, remote: null, files: [{ ...file, path: "next.bin" }] };
    return inventory;
  });
  const screen = await render(<ProjectResources projectId="first" locale="zh-CN" preparing onReady={resumed} />);
  await screen.getByRole("button", { name: "下载缺少的文件" }).click();
  await screen.getByRole("button", { name: "下载并继续" }).click();
  await expect.poll(() => calls.includes("first/download")).toBe(true);
  await screen.rerender(<ProjectResources projectId="next" locale="zh-CN" preparing onReady={resumed} />);
  await expect.element(screen.getByText("next.bin", { exact: true })).toBeVisible();
  complete();
  await expect.poll(() => calls.includes("first/cancel")).toBe(true);
  await expect.element(screen.getByText("next.bin", { exact: true })).toBeVisible();
  expect(calls.filter((item) => item.endsWith("/download"))).toEqual(["first/download"]);
  expect(resumed).not.toHaveBeenCalled();
});
test("long review list can be pinned while work proceeds and never fetches on hover", async () => {
  const calls: string[] = [];
  const entries = Array.from({ length: 200 }, (_, i) => ({ ...file, path: "data/long name " + i + ".bin" }));
  mockIPC(async (_, args) => {
    calls.push((args as { request: { action: string } }).request.action);
    return { ...inventory, changed: 220, files: entries };
  });
  const screen = await render(<ResourceSummary projectId="p" changeId="work" revision={1} locale="en-US" />);
  const button = screen.getByRole("button", { name: /200 of 220/ });
  await button.hover();
  const region = screen.getByRole("region");
  await expect.element(region).toBeVisible();
  await button.click();
  await screen.rerender(<ResourceSummary projectId="p" changeId="work" revision={1} locale="en-US" executing />);
  expect(region.element().scrollHeight).toBeGreaterThan(region.element().clientHeight);
  expect(calls).toEqual(["summary"]);
});

test("cleanup copies can only be exported and never enter the transfer queue", async () => {
  const calls: string[] = [];
  mockIPC(async (_, args) => {
    calls.push((args as {request: {action: string}}).request.action);
    return {...inventory, files: [], retained: [{...file, state:"retained", available:true}]};
  });
  const screen = await render(<ProjectResources projectId="p" locale="zh-CN" />);
  await screen.getByText(/清理工作区时保留的副本/).click();
  await screen.getByRole("button", {name:"导出副本"}).click();
  await expect.poll(() => calls).toEqual(["list", "exportRetained"]);
  expect(screen.getByRole("button", {name:"上传文件内容"}).query()).toBeNull();
});

test("an unresolved workspace file offers recheck, not fill or download", async () => {
  const blocked = vi.fn();
  mockIPC(async () => ({ ...inventory, files: [{...file, state:"conflict"}] }));
  const screen = await render(<ProjectResources projectId="p" changeId="work" revision={1} locale="zh-CN" preparing onBlocked={blocked} />);
  await expect.element(screen.getByText(/请先在原工作区解决冲突/)).toBeVisible();
  expect(blocked).toHaveBeenLastCalledWith(true);
  expect(screen.getByRole("button", {name:"填充到工作区"}).query()).toBeNull();
  expect(screen.getByRole("button", {name:"下载缺少的文件"}).query()).toBeNull();
});

test("minimum desktop window keeps long managed paths readable and returns keyboard focus", async () => {
  const original = [window.innerWidth, window.innerHeight] as const;
  const path = "images/" + "unbroken-name-".repeat(12) + ".bin";
  const calls: string[] = [];
  mockIPC(async (_, args) => {
    calls.push((args as { request: { action: string } }).request.action);
    return { ...inventory, changed: 1, files: [{ ...file, path }] };
  });
  try {
    await page.viewport(380, 560);
    const screen = await render(<ResourceSummary projectId="p" changeId="work" revision={1} locale="zh-CN" />);
    const trigger = screen.getByRole("button", { name: /独立管理/ });
    await trigger.click();
    const region = screen.getByRole("region");
    await expect.element(region).toBeVisible();
    const element = region.element() as HTMLElement;
    expect(element.textContent).toContain(path);
    expect(element.getBoundingClientRect().left).toBeGreaterThanOrEqual(0);
    expect(element.getBoundingClientRect().right).toBeLessThanOrEqual(380);
    expect(element.getBoundingClientRect().top).toBeGreaterThanOrEqual(0);
    expect(element.getBoundingClientRect().bottom).toBeLessThanOrEqual(560);
    expect(element.scrollWidth).toBeLessThanOrEqual(element.clientWidth + 1);
    element.focus();
    await userEvent.keyboard("{Escape}");
    await expect.element(trigger).toHaveFocus();
    expect(calls).toEqual(["summary"]);
  } finally {
    await page.viewport(...original);
  }
});

test("the chosen remote's upload endpoint is confirmed and sent independently of its download URL", async () => {
  const backup = { name: "backup", download: "https://read.example.test/objects", upload: "https://write.example.test/objects", uploads: {} };
  const sent = vi.fn();
  mockIPC(async (_, args) => {
    const request = (args as { request: { action: string } }).request;
    if (request.action === "upload") sent(request);
    return {
      ...inventory,
      remotes: [{ name: "origin", download: inventory.remote, upload: inventory.remote, uploads: {} }, backup],
      files: [{ ...file, available: true, state: "ready" }],
    };
  });
  const screen = await render(<ProjectResources projectId="p" locale="zh-CN" />);
  await screen.getByRole("combobox", { name: "文件远端" }).selectOptions("backup");
  await screen.getByRole("button", { name: "上传文件内容", exact: true }).click();
  await expect.element(screen.getByText(backup.upload)).toBeVisible();
  expect(sent).not.toHaveBeenCalled();
  await screen.getByRole("button", { name: "确认" }).click();
  await expect.poll(() => sent.mock.calls.length).toBe(1);
  expect(sent.mock.calls[0]?.[0]).toMatchObject({ remoteName: backup.name, remote: backup.upload, oid: file.oid });
});
