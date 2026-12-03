import { afterEach, expect, test } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { SdableMessageStatic, UserMessageDisclosure } from "./UserMessageDisclosure";
import "../../styles/app.scss";
import "./assistantMessage.scss";

let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();  });

test.each(["工作轮次自动推进", "手动运行命令", "恢复工作", "需要换行的很长消息标题".repeat(8)])("%s 的折叠正文不撑宽消息，展开和收起保留原文", async title => {
  host = document.body.appendChild(document.createElement("div"));
  host.style.width = "400px";

  const body = "实际发送的完整任务正文。".repeat(70);
  await renderReact(<>
    <div className="assistant-message__user-bubble" data-static><SdableMessageStatic title={title} /></div>
    <div className="assistant-message__user-bubble" data-collapsible><UserMessageDisclosure title={title}><div>{body}</div></UserMessageDisclosure></div>
    <div className="assistant-message__user-bubble" data-ordinary>普通短消息</div>
  </>, { container: host! });
  const bubble = host.querySelector<HTMLElement>("[data-collapsible]")!;
  const reference = host.querySelector<HTMLElement>("[data-static]")!;
  const button = bubble.querySelector("button")!;
  const width = () => bubble.getBoundingClientRect().width;
  expect(Math.abs(width() - reference.getBoundingClientRect().width)).toBeLessThan(2);
  expect(bubble.scrollWidth).toBe(bubble.clientWidth);
  expect(host.scrollWidth).toBe(host.clientWidth);
  await userEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("true");
  expect(bubble.textContent).toContain(body);
  expect(width()).toBeLessThanOrEqual(300);
  await userEvent.click(button);
  expect(button.getAttribute("aria-expanded")).toBe("false");
  expect(Math.abs(width() - reference.getBoundingClientRect().width)).toBeLessThan(2);
  expect(host.querySelector<HTMLElement>("[data-ordinary]")!.getBoundingClientRect().width).toBeLessThan(150);
});
