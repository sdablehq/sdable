import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { ActivityItem } from "./AssistantActivity";
import { serializeActivityItem } from "./activityParts";
import { projectEvent } from "./presentation/projectEvent";
import { zhCN } from "../../i18n/locales/zh-CN";
import type { SessionEvent, SessionMessagePart, SessionMessagePartStatus } from "../../types/session";
import "../../styles/app.scss";

afterEach(async () => { await cleanup(); vi.restoreAllMocks(); });
const part = (id: string, status: SessionMessagePartStatus): SessionMessagePart => ({ id, kind: "toolCall", status, toolName: "Inspect", text: "", arguments: "same input", argumentsTruncated: false, result: "same output", resultTruncated: false, actionExecutionId: null });
function items(parts: SessionMessagePart[]) {
  const event: SessionEvent = { eventId: "history", sequence: 1, kind: "assistantMessage", content: "", parts };
  return projectEvent(event, undefined, "codex", false).groups.flatMap(group => group.kind === "agentActivity" ? group.items.map(serializeActivityItem) : []);
}
test("历史 Part 原始状态在详情可读，后续成功不改旧诊断或摘要", async () => {
  const historical = items([part("running", "running"), part("complete", "complete"), part("incomplete", "incomplete"), part("failed", "failed")]);
  expect(historical.map(item => item.current)).toEqual([false, false, false, false]);
  const copied = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  const activities = (values: typeof historical) => <>{values.map(item => <ActivityItem key={item.id} item={item} copy={zhCN} />)}</>;
  const { container: host, rerender } = await render(activities(historical));
  const disclosures = () => [...host!.querySelectorAll<HTMLDetailsElement>(".assistant-activity__item")];
  for (const element of disclosures()) {
    const heading = element.querySelector("summary")!;
    expect(heading.textContent).not.toMatch(/失败|阻塞|未完成/);
    await userEvent.click(heading);
    expect(element.textContent).toContain("same input"); expect(element.textContent).toContain("same output");
    await userEvent.click(element.querySelector<HTMLElement>(".tool-details__raw > summary")!);
  }
  const originalStatus = (element: HTMLDetailsElement) => [...element.querySelectorAll(".tool-details__raw > section")]
    .find(section => section.querySelector("h4")?.textContent === zhCN.toolDetailField("partStatus"))?.querySelector("pre")?.textContent;
  expect(disclosures().map(originalStatus)).toEqual(["running", "complete", "incomplete", "failed"]);
  expect(disclosures()[2]!.querySelector(".error-projection")).toBeNull();
  expect(disclosures()[2]!.querySelector(`[aria-label="${zhCN.toolDetailRaw}"]`)).not.toBeNull();
  const failed = disclosures()[3]!;
  expect(failed.querySelector(".error-projection")).not.toBeNull();
  await userEvent.click(failed.querySelector<HTMLButtonElement>('[aria-label="复制报错信息"]')!);
  await vi.waitFor(() => expect(copied).toHaveBeenCalled());
  expect(copied.mock.calls[0]?.[0]).toContain("failed"); expect(copied.mock.calls[0]?.[0]).toContain("same output");
  await rerender(activities(items([part("running", "running"), part("complete", "complete"), part("incomplete", "incomplete"), part("failed", "failed"), { ...part("later", "complete"), result: "later success" }])));
  expect(disclosures()[3]?.querySelector(".tool-details__raw")?.textContent).toContain("failed");
  expect(disclosures()[3]?.textContent).toContain("same output");
  expect(disclosures()[3]?.querySelector("summary")?.textContent).not.toMatch(/失败|阻塞|未完成/);
});

test("SDable MCP 使用普通活动外观并保留来源和结果", async () => {
  const [item] = items([{ ...part("mcp", "incomplete"), toolName: "mcp.sdable.sdable_read_context", arguments: '{"ref":"material:1"}', result: '{"error":"expired"}' }]);
  const { container: host } = await render(<ActivityItem item={item!} copy={zhCN}/>);
  await userEvent.click(host.querySelector("summary")!);
  expect(host.textContent).toContain("mcp.sdable.sdable_read_context");
  expect(host.textContent).toContain("material:1");
  expect(host.textContent).toContain("expired");
});
