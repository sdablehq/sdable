import assert from "node:assert/strict";
import { test } from "vitest";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { NodeRuntimePanel } from "../../../apps/desktop/src/features/settings/NodeRuntimePanel.tsx";
import { locales } from "../../../apps/desktop/src/i18n/locales.ts";
import { createStartupRuntime } from "../../../apps/desktop/src/lib/startupRuntime.ts";
import type { OpenSpecRuntimeStatus } from "../../../apps/desktop/src/types/semantics.ts";

const runtime: OpenSpecRuntimeStatus = {
  checks: [],
  nodeSelection: "selected",
  node: { available: true, supported: true, command: "/saved/node", version: "24.0.0", minimumVersion: "22.20.0", source: "selected", npm: null },
  executionBasis: null,
  nodeCandidates: [],
  cliAvailable: true,
  cliPath: "/saved/openspec",
  cliVersion: "1.0.0",
};

test("startup discovery runs once and subscribers share its result", async () => {
  const startup = createStartupRuntime();
  assert.equal(startup.read(), undefined);
  let calls = 0;
  const probe = async () => { calls++; return runtime; };
  startup.start(probe);
  const first = startup.read();
  startup.start(probe);
  assert.equal(first, startup.read());
  assert.deepEqual(await first, { runtime });
  assert.equal(calls, 1);
});

test("startup failure is observable without a rejected background promise", async () => {
  const startup = createStartupRuntime();
  startup.start(async () => { throw new Error("node offline"); });
  const result = await startup.read();
  assert.match(String(result?.error), /node offline/);
});

test("subscribers can mount before preparation completes without starting discovery", async () => {
  const startup = createStartupRuntime();
  const observations: unknown[] = [];
  let abandoned = false;
  const cancel = startup.subscribe(() => { abandoned = true; });
  cancel();
  startup.subscribe(pending => { observations.push(pending); });
  assert.equal(startup.read(), undefined);
  assert.equal(observations.length, 0);
  let calls = 0;
  startup.start(async () => { calls++; return runtime; });
  startup.start(async () => { throw new Error("duplicate discovery"); });
  startup.subscribe(pending => { observations.push(pending); });
  assert.equal(observations.length, 2);
  assert.equal(observations[0], observations[1]);
  assert.deepEqual(await startup.read(), { runtime });
  assert.equal(calls, 1);
  assert.equal(abandoned, false);
});

test("setup guide shows planning readiness while only settings show the tool name and version", () => {
  const t = locales["zh-CN"];
  const props = {
    runtime: {
      ...runtime,
      checks: [{ id: "openspec", title: "OpenSpec", state: { status: "settled", conclusion: { kind: "passed" } } }],
    } satisfies OpenSpecRuntimeStatus,
    refreshing: false, busy: false, error: null,
    onRefresh: () => {}, onSelect: () => {}, onChoose: () => {}, t,
  };
  const guide = renderToStaticMarkup(createElement(NodeRuntimePanel, { ...props, showOpenSpec: false }));
  assert.match(guide, /方案工具/);
  assert.doesNotMatch(guide, /OpenSpec|1\.0\.0/);
  const settings = renderToStaticMarkup(createElement(NodeRuntimePanel, props));
  assert.match(settings, /OpenSpec/);
  assert.match(settings, /1\.0\.0/);
});
