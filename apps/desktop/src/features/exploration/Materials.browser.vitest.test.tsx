import { afterEach, expect, test } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { isolatedPage, materialSize, packageResources, relativePath } from "./artifactMaterials";

afterEach(cleanup);

test("counts the same UTF-8 and encoded image bytes as the published package", () => {
  expect(materialSize({ path: "file.md", content: "图" })).toBe(3);
  expect(materialSize({ path: "a.png", content: "YQ==", encoding: "base64" })).toBe(4);
});

test("inline UTF-8 SVG stays an image and external assets stay blocked", () => {
  const { resource } = packageResources([]);
  const svg = '<svg xmlns="http://www.w3.org/2000/svg">\n<path fill="#202629"/></svg>';
  for (const body of [encodeURIComponent(svg), svg.replace("\n", "%0A").replace("#", "%23")]) {
    const src = resource("index.html", "data:image/svg+xml," + body);
    expect(src).toBe("data:image/svg+xml;base64," + btoa(svg));
  }
  expect(resource("index.html", "data:image/svg+xml,%3Cscript%3E")).toBe("");
  expect(resource("index.html", "https://example.org/a.svg")).toBe("");
});

test("resolves relative paths inside the bundle only", () => {
  expect(relativePath("a/b.html", "../images/%E5%9B%BE.png?ver=1")).toBe("images/图.png");
  for (const ref of [
    "../../file",
    "./%2e%2e/%2e%2e/file",
    "/img",
    "//remote",
    "file:///tmp/x",
    "sdable-artifact:x",
    "tauri://localhost",
    "a%2fb",
    "..\\a",
  ]) {
    expect(relativePath("a/b.html", ref)).toBeUndefined();
  }
});

test("runs packaged scripts and styles but isolates the app, requests and frame navigation", async () => {
  const srcDoc = isolatedPage(
    "a/b.html",
    `<meta http-equiv="refresh" content="0;url=https://example.invalid">
    <base href="https://example.invalid"><link rel="stylesheet" href="./theme/main.css">
    <a href="javascript:alert(1)">bad</a><img src="//example.invalid/i">
    <script src="tauri://localhost"></script><script src="../client.js"></script>`,
    [
      { path: "a/theme/main.css", content: "body{color:rgb(100, 20, 30);background-image:url(../test.png)}" },
      { path: "a/test.png", content: "YQ==", encoding: "base64" },
      {
        path: "client.js",
        content: `
      addEventListener("load", async () => {
        let blocked = false;
        try { parent.parent.document.body } catch { blocked = true }
        let offline = false;
        try { await fetch("data:text/plain,hello") } catch { offline = true }
        const style = getComputedStyle(document.body);
        parent.parent.postMessage({ tag:"isolated", blocked, offline, color:style.color, image:style.backgroundImage }, "*");
        location.href = 'data:text/html,<script>parent.parent.postMessage({tag:"escaped"},"*")<\\/script>';
      });`,
      },
    ],
  );
  expect(srcDoc).not.toMatch(/example.invalid|tauri:|javascript:alert/);
  const messages: unknown[] = [];
  const receive = (event: MessageEvent) => {
    if (event.data?.tag === "isolated" || event.data?.tag === "escaped") messages.push(event.data);
  };
  window.addEventListener("message", receive);
  try {
    await render(<iframe sandbox="allow-scripts" srcDoc={srcDoc} />);
    await expect.poll(() => messages.length).toBe(1);
    expect(messages[0]).toEqual({
      tag: "isolated",
      blocked: true,
      offline: true,
      color: "rgb(100, 20, 30)",
      image: expect.stringContaining("data:image/png;base64,YQ=="),
    });
    await new Promise((resolve) => setTimeout(resolve, 120));
    expect(messages).toHaveLength(1);
  } finally {
    window.removeEventListener("message", receive);
  }
});
