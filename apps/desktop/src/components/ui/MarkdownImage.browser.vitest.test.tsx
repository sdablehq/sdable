import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render } from "vitest-browser-react/pure";
import { markdownComponents } from "../../features/chat/AssistantMarkdown";
import { WorkerMarkdownBody } from "../../features/chat/presentation/markdownView";
import { ChatRenderCacheProvider } from "./chatRenderCache";
import { MarkdownReferenceSourceProvider } from "./markdownReferenceSource";
import { MarkdownView } from "./MarkdownView";

afterEach(async () => {
  await cleanup();
  clearMocks();
  vi.restoreAllMocks();
});

function png() {
  const bytes = atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII=");
  return Uint8Array.from(bytes, char => char.charCodeAt(0)).buffer;
}

function message(text: string, sessionId = "one", scope = {}, worker = true) {
  return <ChatRenderCacheProvider scope={scope}>
    <MarkdownReferenceSourceProvider value={{ kind: "session", sessionId }}>
      <div className="assistant-thread__viewport" style={{ maxHeight: 650, overflow: "auto" }}>
        {worker ? <WorkerMarkdownBody text={text} components={markdownComponents} />
          : <MarkdownView content={text} className="assistant-markdown" />}
      </div>
    </MarkdownReferenceSourceProvider>
  </ChatRenderCacheProvider>;
}

const images = () => Array.from(document.querySelectorAll<HTMLImageElement>(".markdown-image img"));
const ready = () => images().filter(img => img.naturalWidth === 1);

test.each([true, false])("session Markdown reads host files and keeps unsafe URLs out (worker %s)", async worker => {
  const reads: unknown[] = [];
  mockIPC((command, args) => {
    expect(command).toBe("read_chat_image");
    reads.push(args);
    return png();
  });
  const text = [
    "![绝对](/private/tmp/1.png)", "![相对](./docs/图%202.png)", "![跨目录](../other/3.png)",
    "![文件][file]", "![网络](file://server/share.png)", "![协议](javascript:alert%281%29)",
    "![共享](//host/file.png)", "![内嵌](data:text/html,bad)", "[链接](file:///tmp/page.html)",
    "![盘符](C:/shots/a%20b.png)", "![本地](file:///D:/shots/5.png)", "![相对盘符](D:other.png)",
    "[file]: file:///tmp/4.png",
  ].join("\n\n");
  await render(message(text, "one", {}, worker));
  await vi.waitFor(() => expect(ready()).toHaveLength(6));
  expect(images().every(img => img.src.startsWith("blob:") && img.loading === "lazy")).toBe(true);
  expect(reads).toHaveLength(6);
  for (const target of ["/private/tmp/1.png", "./docs/图 2.png", "../other/3.png", "/tmp/4.png", "C:/shots/a b.png", "D:/shots/5.png"]) {
    expect(reads).toContainEqual({ sessionId: "one", target });
  }
  expect(document.querySelector("a[href^='file:']")).toBeNull();
  const button = ready()[0]!.closest("button")!;
  button.click();
  await vi.waitFor(() => expect(document.querySelector(".image-view__zoom img")).not.toBeNull());
  await userEvent.keyboard("{Escape}");
  expect(document.activeElement).toBe(button);
  expect(document.querySelector(".image-view__zoom")).toBeNull();
});

test("deduplicates visible reads, caches bytes by session and releases object URLs on unmount", async () => {
  const read = vi.fn(png);
  const revoke = vi.spyOn(URL, "revokeObjectURL");
  mockIPC(read);
  const scope = {};
  const body = "![图](one.png) ![相同路径](one.png)";
  const view = await render(message(body, "first", scope));
  await vi.waitFor(() => expect(ready()).toHaveLength(2));
  expect(read).toHaveBeenCalledTimes(1);
  const urls = ready().map(img => img.src);
  await view.rerender(message("No preview", "first", scope));
  await vi.waitFor(() => expect(images()).toHaveLength(0));
  for (const url of urls) expect(revoke).toHaveBeenCalledWith(url);
  await view.rerender(message(body, "first", scope));
  await vi.waitFor(() => expect(ready()).toHaveLength(2));
  expect(read).toHaveBeenCalledTimes(1);
  await view.rerender(message(body, "second", scope));
  await vi.waitFor(() => expect(ready()).toHaveLength(2));
  expect(read).toHaveBeenCalledTimes(2);
});

test("a missing file and a failed decode both retry with fresh bytes", async () => {
  let count = 0;
  mockIPC(() => {
    if (++count === 1) throw new Error("missing");
    return count === 2 ? new ArrayBuffer(3) : png();
  });
  await render(message("![截图](one.png)"));
  const retry = () => document.querySelector<HTMLButtonElement>(".markdown-image__failure button");
  for (const attempt of [1, 2]) {
    await vi.waitFor(() => {
      expect(count).toBe(attempt);
      expect(retry()).not.toBeNull();
    });
    expect(images()).toHaveLength(0);
    retry()!.click();
  }
  await vi.waitFor(() => expect(ready()).toHaveLength(1));
  expect(count).toBe(3);
});

test("a local image below the scroll viewport does not request bytes until approached", async () => {
  const read = vi.fn(png);
  mockIPC(read);
  await render(<div style={{ height: 160, overflow: "auto" }} data-scroll="">
    <div style={{ height: 1400 }} />
    {message("![远处](a.png)")}
  </div>);
  await vi.waitFor(() => expect(document.querySelector(".markdown-image__placeholder")).not.toBeNull());
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  expect(read).not.toHaveBeenCalled();
  const container = document.querySelector<HTMLElement>("[data-scroll]")!;
  container.scrollTop = container.scrollHeight;
  await vi.waitFor(() => expect(ready()).toHaveLength(1));
});

test("a late reply from another session cannot replace or revive an old preview", async () => {
  let finish!: (bytes: ArrayBuffer) => void;
  const pending = new Promise<ArrayBuffer>(resolve => { finish = resolve; });
  const read = vi.fn().mockReturnValueOnce(pending).mockReturnValueOnce(png());
  mockIPC(read);
  const scope = {};
  const view = await render(message("![first](a.png)", "first", scope));
  await vi.waitFor(() => expect(read).toHaveBeenCalledTimes(1));
  await view.rerender(message("![second](a.png)", "second", scope));
  await vi.waitFor(() => expect(ready()[0]?.alt).toBe("second"));
  const src = ready()[0]!.src;
  finish(png());
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  expect(ready().map(img => img.src)).toEqual([src]);
});

test("zoom and the surrounding external link remain independent actions", async () => {
  const commands: string[] = [];
  mockIPC(command => { commands.push(command); return png(); });
  await render(message("[![截图](./a.png)](https://example.org/report)"));
  await vi.waitFor(() => expect(ready()).toHaveLength(1));
  expect(document.querySelector("a button")).toBeNull();
  expect(document.querySelector("a")?.href).toBe("https://example.org/report");
  ready()[0]!.closest("button")!.click();
  await vi.waitFor(() => expect(document.querySelector(".image-view__zoom")).not.toBeNull());
  expect(commands).toEqual(["read_chat_image"]);
});
