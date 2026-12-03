import { createElement } from "react";
import { test, expect } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { zhCN } from "../../i18n/locales/zh-CN";
import { AcceptFinalMessage } from "./AcceptFinalMessage";

test("显示完整的提交标题、正文、破坏性 footer 和 trailer", () => {
  const message = "feat(core)!: 更新\n\n正文\n\nBREAKING CHANGE: 影响\nSdable-Accept: change-1\n";
  const html = renderToStaticMarkup(createElement(AcceptFinalMessage, { message, t: zhCN }));
  expect(html).toContain(message);
  expect(html).toContain("最终提交说明");
});

test("历史消息缺失时提示查看验收检查，不生成提交说明或操作按钮", () => {
  const html = renderToStaticMarkup(createElement(AcceptFinalMessage, { message: null, t: zhCN }));
  expect(html).toContain("尚未记录完整提交说明");
  expect(html).toContain("验收检查中的提示");
  expect(html).not.toContain("<button");
  expect(html).not.toContain("<pre");
});
