import { afterEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { EvidenceContent } from "./EvidenceContent";
import "../../styles/app.scss";

const image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

afterEach(async () => {
  await cleanupReact();
  document.documentElement.removeAttribute("data-theme");
});

async function render(element: Parameters<typeof renderReact>[0]) {
  return await renderReact(element, { container: document.body.appendChild(document.createElement("div")) });
}

test("text evidence reads Markdown only and copies the saved text from the top-right icon", async () => {
  const content = "# 标题\n\n正文 **加粗** 与 `code`";
  await render(<EvidenceContent kind="text" content={content} locale="zh-CN" />);
  await expect.element(page.getByRole("heading", { name: "标题" })).toBeInTheDocument();
  expect(page.getByRole("button", { name: "原始内容", exact: true }).elements()).toHaveLength(0);
  await page.getByRole("button", { name: "复制原文", exact: true }).click();
  expect(await navigator.clipboard.readText()).toBe(content);
  await expect.element(page.getByText("已复制", { exact: true })).toBeInTheDocument();
});

test("code evidence shows the known path, real source line numbers, a short commit and copies the saved snippet", async () => {
  const content = "const answer = 42;\n\nconsole.log(answer);";
  const commit = "a".repeat(40);
  await render(<EvidenceContent kind="code" content={content} locale="zh-CN"
    origin={{ type: "commitFile", path: "src/answer.ts", commit, range: { startLine: 10, endLine: 12 } }} />);
  expect(document.querySelector(".code-view__path")?.textContent).toBe("src/answer.ts");
  expect(document.querySelector(".evidence-content__origin")?.textContent).toBe("代码 · commit aaaaaaaa · src/answer.ts · L10–12");
  const numbers = [...document.querySelectorAll(".code-view__number")].map(node => node.textContent);
  expect(numbers).toEqual(["10", "11", "12"]);
  await expect.poll(() => document.querySelector('.code-view__line span[style*="color"]')).not.toBeNull();
  await page.getByRole("button", { name: "复制提交号 aaaaaaaa", exact: true }).click();
  expect(await navigator.clipboard.readText()).toBe(commit);
  await page.getByRole("button", { name: "复制原文", exact: true }).click();
  expect(await navigator.clipboard.readText()).toBe(content);
});

test("code evidence without a recorded origin uses in-snippet line numbers", async () => {
  await render(<EvidenceContent kind="code" content={"first\nsecond"} locale="zh-CN" />);
  const numbers = [...document.querySelectorAll(".code-view__number")].map(node => node.textContent);
  expect(numbers).toEqual(["1", "2"]);
});

test("terminal evidence renders one read-only terminal and copies the saved output before overwrite and clear", async () => {
  const content = "start\rdone\n\u001b[2Jcleared\n";
  await render(<EvidenceContent kind="terminal" content={content} locale="zh-CN" />);
  expect(document.querySelector('[data-terminal-mode="snapshot"]')).not.toBeNull();
  await expect.poll(() => document.querySelector(".terminal-view .xterm")).not.toBeNull();
  expect(page.getByRole("button", { name: "原始输出", exact: true }).elements()).toHaveLength(0);
  await page.getByRole("button", { name: "复制原文", exact: true }).click();
  expect(await navigator.clipboard.readText()).toBe(content);
});

test("image evidence keeps its ratio, expands into one focus scope and returns focus on close", async () => {
  await render(<EvidenceContent kind="image" content={image} summary="运行截图" locale="zh-CN" />);
  const expand = page.getByRole("button", { name: "放大证明图片", exact: true });
  await expect.element(expand).toBeInTheDocument();
  await expand.click();
  await expect.element(page.getByRole("dialog", { name: "放大的证明图片", exact: true })).toBeInTheDocument();
  await userEvent.keyboard("{Escape}");
  expect(document.querySelector(".image-view__zoom")).toBeNull();
  expect(document.activeElement?.getAttribute("aria-label")).toBe("放大证明图片");
});

test("an unreadable image reports the failure and offers a retry", async () => {
  await render(<EvidenceContent kind="image" content="data:image/png;base64,AAAA" locale="zh-CN" />);
  await expect.element(page.getByRole("button", { name: "重试图片", exact: true })).toBeInTheDocument();
  expect(document.querySelector(".image-view--failed")).not.toBeNull();
});

test("empty evidence is reported instead of posing as loading content", async () => {
  await render(<EvidenceContent kind="text" content="" locale="zh-CN" />);
  await expect.element(page.getByText("材料内容为空", { exact: true })).toBeInTheDocument();
  expect(document.querySelector(".text-view")).toBeNull();
});
