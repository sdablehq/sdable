import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import { FirstUseGuideConfig, type FirstUseGuideStep } from "./FirstUseGuideConfig";

const nodeRuntime = {
  available: true, supported: true, command: "/opt/node/bin/node", version: "24.0.0",
  minimumVersion: "22.20.0", source: "selected", npm: { command: "/opt/node/bin/npm", version: "11.5.0" },
};
const runtime: OpenSpecRuntimeStatus = {
  checks: [], node: nodeRuntime, executionBasis: null, nodeCandidates: [nodeRuntime, { ...nodeRuntime, command: "/usr/local/bin/node", version: "22.20.0" }],
  nodeSelection: "selected", cliAvailable: true, cliPath: "/opt/node/bin/openspec", cliVersion: "1.0.0",
};

afterEach(async () => { await cleanupReact(); vi.clearAllMocks(); });

async function renderConfig(overrides: Partial<Parameters<typeof FirstUseGuideConfig>[0]> & { step: FirstUseGuideStep }) {
  const t = locales["en-US"];
  const { step, ...rest } = overrides;
  const props: Parameters<typeof FirstUseGuideConfig>[0] = {
    projectName: "Example", locale: "en-US", setLocale: vi.fn(), t,
    node: { runtime, historical: false, refreshing: false, busy: false, error: null, onRefresh: vi.fn(), onSelect: vi.fn(), onChoose: vi.fn() },
    nodeReady: true, agent: <div>agent configuration</div>, agentReady: true,
    saving: false, error: null, onNext: vi.fn(), onSkip: vi.fn(), ...rest, step,
  };
  const result = await renderReact(<FirstUseGuideConfig {...props} />);
  return { ...props, result };
}

test("language page applies the selected locale and advances", async () => {
  const rendered = await renderConfig({ step: "language" });
  expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(rendered.t.firstUseGuideLanguageTitle);
  expect(document.querySelectorAll(".first-use-guide__steps li")).toHaveLength(3);
  await page.getByRole("button", { name: rendered.t.languageEn, exact: true }).click();
  expect(rendered.setLocale).toHaveBeenCalledWith("en-US");
  await page.getByRole("button", { name: rendered.t.nextGuide, exact: true }).click();
  expect(rendered.onNext).toHaveBeenCalledOnce();
});

test("Node page shows the active entry, reveals candidates and continues when usable", async () => {
  const rendered = await renderConfig({ step: "node" });
  expect(document.body.textContent).toContain("/opt/node/bin/node");
  expect(document.body.textContent).toContain("v24.0.0");
  await page.getByRole("button", { name: rendered.t.firstUseGuideNodeChoose, exact: true }).click();
  const candidates = document.querySelectorAll<HTMLButtonElement>(".first-use-guide-node__candidates > button:not(.button-cmp)");
  expect(candidates).toHaveLength(2);
  candidates[1]!.click();
  expect(rendered.node.onSelect).toHaveBeenCalledWith("/usr/local/bin/node");
  await page.getByRole("button", { name: rendered.t.runtimeChoose, exact: true }).click();
  expect(rendered.node.onChoose).toHaveBeenCalledOnce();
  await page.getByRole("button", { name: rendered.t.nextGuide, exact: true }).click();
  expect(rendered.onNext).toHaveBeenCalledOnce();
});

test("Node page discovers a missing entry once and retries from the same page", async () => {
  const onRefresh = vi.fn();
  const rendered = await renderConfig({
    step: "node", nodeReady: false,
    node: { runtime: null, historical: false, refreshing: false, busy: false, error: null, onRefresh, onSelect: vi.fn(), onChoose: vi.fn() },
  });
  await vi.waitFor(() => expect(onRefresh).toHaveBeenCalledOnce());
  await page.getByRole("button", { name: rendered.t.retry, exact: true }).click();
  expect(onRefresh).toHaveBeenCalledTimes(2);
});

test("Node page keeps the next step disabled without a usable entry", async () => {
  await renderConfig({
    step: "node", nodeReady: false,
    node: { runtime: { ...runtime, node: { ...nodeRuntime, command: null, available: false } }, historical: false, refreshing: true, busy: false, error: null, onRefresh: vi.fn(), onSelect: vi.fn(), onChoose: vi.fn() },
  });
  expect(document.body.textContent).toContain(locales["en-US"].firstUseGuideNodeChoose);
  expect((document.querySelector(".first-use-guide__actions .button-cmp") as HTMLButtonElement | null)?.disabled).toBe(true);
});

test("Agent page requires a usable default and offers the adjacent skip action", async () => {
  const notReady = await renderConfig({ step: "agent", agentReady: false });
  expect((document.querySelector(".first-use-guide__actions .button-cmp") as HTMLButtonElement | null)?.disabled).toBe(true);
  await page.getByRole("button", { name: notReady.t.firstUseGuideSkip, exact: true }).click();
  expect(notReady.onSkip).toHaveBeenCalledOnce();
  await cleanupReact();
  const ready = await renderConfig({ step: "agent", agentReady: true });
  await page.getByRole("button", { name: ready.t.nextGuide, exact: true }).click();
  expect(ready.onNext).toHaveBeenCalledOnce();
});
