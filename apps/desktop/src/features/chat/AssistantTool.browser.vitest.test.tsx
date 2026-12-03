import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantTool } from "./AssistantTool";
import { toolDetailCopy } from "../../i18n/toolDetailCopy";
import type { SessionMessagePartStatus } from "../../types/session";
import "../../styles/app.scss";


let container: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();


  container = undefined;
  vi.restoreAllMocks();
});

const bigArguments = JSON.stringify({ command: "x".repeat(100_000), end: "ENDMARK" });

async function render(extra: {
  disclosure?: { get(): boolean; set(open: boolean): void };
  status?: { type: "running" } | { type: "complete" } | { type: "incomplete"; reason: "other" };
  partStatus?: SessionMessagePartStatus;
} = {}) {
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<AssistantTool
    addResult={() => {}}
    resume={() => {}}
    respondToApproval={async () => {}}
    type="tool-call"
    toolCallId="tool:running"
    toolName="Shell"
    argsText={bigArguments}
    args={{}}
    result="done"
    status={extra.status ?? { type: "running" }}
    runningLabel="运行中"
    completeLabel="完成"
    locale="zh-CN"
    copy={toolDetailCopy["zh-CN"]}
    {...extra} />, { container: container! });
}

test("a running tool stays collapsed with a bounded preview rather than parsing the full payload", async () => {
  const parse = vi.spyOn(JSON, "parse");
  await render();
  await expect.poll(() => Boolean(container!.querySelector(".assistant-tool"))).toBe(true);
  const details = container!.querySelector<HTMLDetailsElement>(".assistant-tool")!;
  expect(details.open).toBe(false);
  expect(container!.querySelector(".assistant-tool__content")).toBeNull();
  const preview = container!.querySelector(".assistant-tool__preview")!.textContent ?? "";
  expect(preview.length).toBeLessThanOrEqual(240);
  expect(container!.querySelector(".assistant-tool__omitted")?.textContent).toContain("省略");
  expect(container!.querySelector(".assistant-tool__status")?.textContent).toBe("运行中");
  expect(parse.mock.calls.some(([value]) => value === bigArguments)).toBe(false);
  expect(container!.textContent).not.toContain("ENDMARK");

  await userEvent.click(details.querySelector("summary") as Element);
  await expect.poll(() => details.open).toBe(true);
  await expect.poll(() => container!.textContent).toContain("ENDMARK");
  expect(parse.mock.calls.some(([value]) => value === bigArguments)).toBe(true);
});

test("an incomplete tool reports its real status instead of complete", async () => {
  await render({ status: { type: "incomplete", reason: "other" } });
  await expect.poll(() => container!.querySelector(".assistant-tool__status")?.textContent).toBe("未完成");
});

test.each(["failed", "incomplete"] as const)("原始%s状态经详情消费，只有明确failed显示失败诊断", async partStatus => {
  await render({ partStatus, status: { type: "complete" } });
  expect(container!.querySelector(".assistant-tool__status")?.textContent).toBe(partStatus === "failed" ? "失败" : "未完成");
  await userEvent.click(container!.querySelector(".assistant-tool > summary")!);
  expect(container!.querySelector(".error-projection") !== null).toBe(partStatus === "failed");
  await userEvent.click(container!.querySelector(".tool-details__raw > summary")!);
  expect(container!.querySelector(".tool-details__raw")?.textContent).toContain(partStatus);
});

test("the expanded reading choice is controlled and can be restored", async () => {
  let open = false;
  await remove();
  await render({ disclosure: { get: () => open, set: next => { open = next; } } });
  const details = container!.querySelector<HTMLDetailsElement>(".assistant-tool")!;
  expect(details.open).toBe(false);
  await userEvent.click(details.querySelector("summary") as Element);
  expect(open).toBe(true);
});

async function remove() {
  await cleanupReact();


  container = undefined;
}
