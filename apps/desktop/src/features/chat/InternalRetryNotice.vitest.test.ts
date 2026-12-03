import assert from "node:assert/strict";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { test } from "vitest";
import { locales } from "../../i18n/locales";
import { InternalRetryNotice } from "./InternalRetryNotice";

const copy = locales["zh-CN"];

test("the wait shows the Agent, the real reason and only the progress facts supplied", () => {
  const html = renderToStaticMarkup(createElement(InternalRetryNotice, {
    retry: { eventId: "assistant", reason: "rate_limit_error", attempt: 2, maxAttempts: 4 },
    agentName: "Claude", copy, locale: "zh-CN",
  }));
  assert.match(html, /Claude 正在重试/);
  assert.match(html, /rate_limit_error/);
  assert.match(html, /第 2 \/ 4 次尝试/);
  assert.doesNotMatch(html, /下次尝试/);
  assert.doesNotMatch(html, /%|倒计时|剩余/);
});

test("a source without counters produces no attempt, limit or next-time claim", () => {
  const html = renderToStaticMarkup(createElement(InternalRetryNotice, {
    retry: { eventId: "assistant", reason: "Connection to Codex was lost" },
    agentName: "Codex", copy, locale: "zh-CN",
  }));
  assert.match(html, /Codex 正在重试/);
  assert.match(html, /Connection to Codex was lost/);
  assert.doesNotMatch(html, /次尝试|下次尝试/);
});

test("the notice renders no retry action of its own", () => {
  const html = renderToStaticMarkup(createElement(InternalRetryNotice, {
    retry: { eventId: "assistant", reason: "Reconnecting", nextRetryAt: "2026-10-02T12:00:05.000Z" },
    agentName: "Codex", copy, locale: "zh-CN",
  }));
  assert.match(html, /下次尝试/);
  assert.doesNotMatch(html, /<button/);
});
