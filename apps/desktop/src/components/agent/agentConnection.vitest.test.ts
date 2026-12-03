import assert from "node:assert/strict";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { test } from "vitest";
import { connectionStateLabel, connectionActionLabel } from "./agentConnection";
import { CheckList } from "../ui/CheckList";
import { locales } from "../../i18n/locales";
import { agentConnectionLayersFixture } from "../../../../../quality/fixtures/data/domain-data";

const t = locales["zh-CN"];

test("Node检查失败复用现有共享诊断展示，保留来源身份、阶段及复制入口", () => {
  const error = { code: 30003, message: "Node probe failed", data: { errorId: "node-probe-original", module: "node-runtime", scenario: "probe",
    context: { stage: "spawn", osError: "permission denied", stderr: "probe denied" } } };
  const layers = agentConnectionLayersFixture({ adapter: "codex", nextAction: "node",
    node: { state: "missing", version: null, detail: error.message },
    checks: [{ id: "node", title: "Node", state: { status: "settled", conclusion: { kind: "failed", error } } }] });
  const markup = renderToStaticMarkup(createElement(CheckList, { checks: layers.checks, label: t.agentChecks,
    t, orientation: "horizontal", density: "compact", locale: "zh-CN" }));
  for (const value of ["30003", "node-probe-original", "node-runtime", "spawn", "permission denied", "复制报错信息"]) assert.ok(markup.includes(value), value);
});

test("未检查运行时提供重新检查而非登录或连接", () => {
  const detail = "Runtime opencode-cli has not been checked; check this option in Settings";
  const layers = agentConnectionLayersFixture({ adapter: "opencode", nextAction: "runtime", connection: { state: "disconnected", version: null, detail: null },
    availability: { state: "unknown", detail, repair: "loginShell", options: [] } });
  assert.equal(connectionStateLabel(layers, t), t.agentNotChecked);
  assert.equal(connectionActionLabel(layers, t), t.agentRuntimeRecheck);
});
