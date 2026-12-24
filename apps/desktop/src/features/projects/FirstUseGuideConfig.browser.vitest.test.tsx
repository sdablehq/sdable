import { useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales, type Locale } from "../../i18n/locales";
import "../../styles/app.scss";
import "./first-use-guide.scss";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import { FirstUseGuideConfig, type FirstUseGuideStep } from "./FirstUseGuideConfig";
import { AgentConnectionsPanel } from "../settings/AgentConnectionsPanel";
import { AgentIntentsPanel } from "../settings/AgentIntentsPanel";
import { agentIntentCopy } from "../../i18n/agentIntentCopy";
import { agentConfigurationFixture, agentConnectionLayersFixture, agentDefinitionFixture, agentMetadataEntryFixture, agentModelFixture, agentProbeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { intentFixture } from "../../../../../quality/fixtures/data/intent";

const nodeRuntime = {
  available: true, supported: true, command: "/opt/node/bin/node", version: "24.0.0",
  minimumVersion: "22.20.0", source: "selected", npm: { command: "/opt/node/bin/npm", version: "11.5.0" },
};
const runtime: OpenSpecRuntimeStatus = {
  checks: [], node: nodeRuntime, executionBasis: null, nodeCandidates: [nodeRuntime, { ...nodeRuntime, command: "/usr/local/bin/node", version: "22.20.0" }],
  nodeSelection: "selected", cliAvailable: true, cliPath: "/opt/node/bin/openspec", cliVersion: "1.0.0",
};

beforeEach(async () => { await page.viewport(1280, 720); });
afterEach(async () => { await cleanupReact(); vi.clearAllMocks(); await page.viewport(1280, 720); });

async function renderConfig(overrides: Partial<Parameters<typeof FirstUseGuideConfig>[0]> & { step: FirstUseGuideStep }) {
  const t = locales["en-US"];
  const { step, ...rest } = overrides;
  const props: Parameters<typeof FirstUseGuideConfig>[0] = {
    locale: "en-US", setLocale: vi.fn(), t,
    node: { runtime, historical: false, refreshing: false, busy: false, error: null, onRefresh: vi.fn(), onSelect: vi.fn(), onChoose: vi.fn() },
    nodeReady: true, agent: <div>agent configuration</div>, agentReady: true,
    saving: false, error: null, onNext: vi.fn(), onBack: vi.fn(), onSkip: vi.fn(), ...rest, step,
  };
  const result = await renderReact(<FirstUseGuideConfig {...props} />);
  return { ...props, result };
}

function centerY(element: Element) {
  const rect = element.getBoundingClientRect();
  return (rect.top + rect.bottom) / 2;
}

test("default Agent, model submenu and permission remain interactive above the scrolling guide", async () => {
  await page.viewport(980, 600);
  const t = locales["zh-CN"];
  const copy = agentIntentCopy["zh-CN"];
  const projection = intentFixture(null);
  const save = vi.fn();
  const metadata = {
    configurationRevision: "1",
    definitions: [agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational" })],
    entries: { codex: agentMetadataEntryFixture({ adapter: "codex", probe: agentProbeFixture({ id: "codex", chatCapable: true }),
      models: [agentModelFixture({ id: "first", name: "First model" })] }) },
  };
  await renderConfig({ step: "agent", locale: "zh-CN", t, agent: <>
    <div style={{ height: 620 }} />
    <AgentIntentsPanel state={{ projection, saving: false, error: null, readError: null, saveError: null, refresh: vi.fn(), save }}
      metadata={metadata} t={t} locale="zh-CN" onRetryModels={vi.fn()} />
  </> });
  await page.getByRole("button", { name: copy.add, exact: true }).click();
  const trigger = page.getByRole("combobox", { name: copy.selectAgent, exact: true });
  const card = document.querySelector(".first-use-guide__card")!;
  const top = card.getBoundingClientRect().top;
  await trigger.click();
  await vi.waitFor(() => expect(document.querySelector(".model-selector__item")).not.toBeNull());
  const guide = document.querySelector(".first-use-guide-dialog:modal")!;
  expect(guide.contains(document.querySelector(".model-selector__item"))).toBe(true);
  expect(card.getBoundingClientRect().top).toBe(top);
  await page.getByRole("option", { name: "Codex" }).click();
  await page.getByRole("button", { name: t.agentModel, exact: true }).click();
  await page.getByRole("menuitem", { name: t.agentModel, exact: true }).hover();
  await page.getByRole("menuitem", { name: "First model" }).click();
  await userEvent.keyboard("{Escape}{Escape}");
  await page.getByRole("combobox", { name: t.agentPermissionMode, exact: true }).click();
  await page.getByRole("option", { name: t.agentPermissionRequestApproval, exact: true }).click();
  expect(guide.matches(":modal")).toBe(true);
  expect(guide.querySelector(".agent-intents__default-row")?.textContent).toContain("First model");
  expect((page.getByRole("button", { name: copy.save, exact: true }).element() as HTMLButtonElement).disabled).toBe(false);
  expect(save).not.toHaveBeenCalled();
});

async function renderAgentStep() {
  const t = locales["en-US"];
  const onUseCodexApp = vi.fn();
  await renderConfig({ step: "agent", agent: <AgentConnectionsPanel t={t} error={null}
    configuration={agentConfigurationFixture({ revision: "1" })}
    definitions={[agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational",
      runtimeOptions: [{ id: "codex-cli", label: "CLI", runtimeContract: "acp" }, { id: "codex-app", label: "App", runtimeContract: "acp" }],
      connectionProtocol: { kind: "acp", delivery: "managed" } })]}
    connectionLayers={[agentConnectionLayersFixture({ adapter: "codex", nextAction: "none" })]}
    metadataEntries={{}} connectionDetailsByAdapter={{}} connectionStatesByAdapter={{}}
    onConnect={vi.fn()} onRunLogin={vi.fn()} onOpenAuthConfiguration={vi.fn()} onSaveApiKey={vi.fn()}
    onRemoveApiKey={vi.fn()} onAuthenticationChange={vi.fn()} onUseSystem={vi.fn()} onUseCodexApp={onUseCodexApp} /> });
  return { t, onUseCodexApp };
}

test("a connected Agent's runtime switch can be cancelled or confirmed above the guide", async () => {
  const { t, onUseCodexApp } = await renderAgentStep();
  const select = page.getByRole("button", { name: "App", exact: true });
  const dialog = page.getByRole("dialog", { name: t.agentSelectionConfirmTitle, exact: true });
  await select.click();
  expect(dialog.element().matches(":modal")).toBe(true);
  await userEvent.keyboard("{Escape}");
  await vi.waitFor(() => expect(document.querySelector("#agent-selection-title")).toBeNull());
  expect(onUseCodexApp).not.toHaveBeenCalled();
  await select.click();
  await dialog.getByRole("button", { name: t.agentSelectionConfirm, exact: true }).click();
  expect(onUseCodexApp).toHaveBeenCalledOnce();
  expect(document.querySelector(".first-use-guide-dialog:modal")).not.toBeNull();
});

test("the guide keeps custom Agent controls reachable and restores focus to the add button", async () => {
  const { t } = await renderAgentStep();
  const trigger = page.getByRole("button", { name: t.customAgents, exact: true });
  const button = trigger.element();
  await trigger.click();
  expect(document.querySelector(".custom-agents-dialog:modal")).not.toBeNull();
  const dialog = page.getByRole("dialog", { name: t.customAgents, exact: true });
  await dialog.getByRole("button", { name: t.customAgentAdd, exact: true }).click();
  const id = dialog.getByRole("textbox", { name: t.customAgentId, exact: true });
  await id.fill("my-agent");
  await userEvent.keyboard("{Escape}");
  expect((id.element() as HTMLInputElement).value).toBe("my-agent");
  await dialog.getByRole("button", { name: t.cancel, exact: true }).click();
  await userEvent.keyboard("{Escape}");
  await vi.waitFor(() => expect(document.activeElement).toBe(button));
  expect(document.querySelector(".first-use-guide-dialog:modal")).not.toBeNull();
  await trigger.click();
  await dialog.getByRole("button", { name: t.close, exact: true }).click();
  await vi.waitFor(() => expect(document.activeElement).toBe(button));
});

test("language page offers two standard radios that apply the selection", async () => {
  const rendered = await renderConfig({ step: "language" });
  const t = rendered.t;
  expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle);
  expect(document.querySelector(".first-use-guide__brand")?.textContent).toBe(t.brand);
  expect(document.querySelectorAll(".first-use-guide__steps li")).toHaveLength(4);
  expect(document.querySelectorAll(".first-use-guide__step-line")).toHaveLength(3);
  const radios = document.querySelectorAll<HTMLInputElement>(".first-use-guide-language input[type='radio']");
  expect(radios).toHaveLength(2);
  expect(new Set(Array.from(radios, (radio) => radio.name))).toEqual(new Set(["first-use-guide-language"]));
  expect(radios[1]?.checked).toBe(true);
  expect(document.querySelector(".first-use-guide__actions .first-use-guide__back")).toBeNull();
  await page.getByRole("radio", { name: t.languageZh, exact: true }).click();
  expect(rendered.setLocale).toHaveBeenCalledWith("zh-CN");
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  expect(rendered.onNext).toHaveBeenCalledOnce();
});

test("language radios change with the keyboard", async () => {
  const stateful = (setLocale: (locale: Locale) => void) => {
    function Controlled() {
      const [locale, apply] = useState<Locale>("en-US");
      return <FirstUseGuideConfig
        step="language" locale={locale} setLocale={(next) => { apply(next); setLocale(next); }} t={locales["en-US"]}
        node={{ runtime, historical: false, refreshing: false, busy: false, error: null, onRefresh: vi.fn(), onSelect: vi.fn(), onChoose: vi.fn() }}
        nodeReady agent={<div>agent configuration</div>} agentReady saving={false} error={null} onNext={vi.fn()} onBack={vi.fn()} onSkip={vi.fn()} />;
    }
    return <Controlled />;
  };
  const setLocale = vi.fn();
  await renderReact(stateful(setLocale));
  const english = page.getByRole("radio", { name: locales["en-US"].languageEn, exact: true });
  await english.click();
  english.element().focus();
  await userEvent.keyboard("{ArrowDown}");
  await vi.waitFor(() => expect(setLocale).toHaveBeenCalledWith("zh-CN"));
  expect((page.getByRole("radio", { name: locales["en-US"].languageZh, exact: true }).element() as HTMLInputElement).checked).toBe(true);
});

test("brand and current-step content share the dialog's horizontal midline", async () => {
  await renderConfig({ step: "language" });
  const card = document.querySelector(".first-use-guide__card")!;
  const brand = document.querySelector(".first-use-guide__brand")!;
  expect(getComputedStyle(brand).backgroundImage).toContain("/assets/brand/guide.svg");
  const brandGroup = Array.from(brand.children);
  const body = document.querySelector(".first-use-guide__body")!;
  const header = document.querySelector(".first-use-guide__header")!.getBoundingClientRect();
  const footer = document.querySelector<HTMLElement>(".first-use-guide__footer")!.getBoundingClientRect();
  const cardRect = card.getBoundingClientRect();
  expect(brand.getBoundingClientRect().left).toBe(cardRect.left);
  expect(brand.getBoundingClientRect().top).toBe(cardRect.top);
  expect(brand.getBoundingClientRect().bottom).toBe(cardRect.bottom);
  const cardMidline = (cardRect.top + cardRect.bottom) / 2;
  const groupTop = Math.min(...brandGroup.map((item) => item.getBoundingClientRect().top));
  const groupBottom = Math.max(...brandGroup.map((item) => item.getBoundingClientRect().bottom));
  expect(Math.abs((groupTop + groupBottom) / 2 - cardMidline)).toBeLessThanOrEqual(1);
  expect(Math.abs(centerY(body) - cardMidline)).toBeLessThanOrEqual(1);
  expect(Math.abs(header.top - cardRect.top)).toBeLessThanOrEqual(1);
  expect(Math.abs(footer.bottom - cardRect.bottom)).toBeLessThanOrEqual(1);
});

test("tall content starts under the step bar and scrolls to the last field", async () => {
  const tail = <div data-agent-tail="" style={{ height: "1400px" }}>tail</div>;
  await renderConfig({ step: "agent", agent: tail });
  const panel = document.querySelector(".first-use-guide__panel")!.getBoundingClientRect();
  const footer = document.querySelector<HTMLElement>(".first-use-guide__footer")!.getBoundingClientRect();
  const content = document.querySelector<HTMLElement>(".first-use-guide__content")!;
  const padding = Number.parseFloat(getComputedStyle(content).paddingTop);
  const title = document.querySelector("#first-use-guide-title")!.getBoundingClientRect();
  expect(content.scrollHeight).toBeGreaterThan(content.clientHeight);
  expect(Math.abs(title.top - (panel.top + padding))).toBeLessThanOrEqual(1);
  content.scrollTop = content.scrollHeight;
  const tailRect = document.querySelector("[data-agent-tail]")!.getBoundingClientRect();
  expect(tailRect.bottom).toBeLessThanOrEqual(footer.top);
});

const failure = new Error("setup guide completion failed");

test("expanded error details stay inside the footer budget and leave the last field reachable", async () => {
  await renderConfig({ step: "agent", error: failure, agent: <div data-agent-tail="" style={{ height: "1400px" }}>tail</div> });
  const panel = document.querySelector<HTMLElement>(".first-use-guide__panel")!;
  const footer = document.querySelector<HTMLElement>(".first-use-guide__footer")!;
  const content = document.querySelector<HTMLElement>(".first-use-guide__content")!;
  const errorScroll = document.querySelector<HTMLElement>(".first-use-guide__error-scroll")!;
  document.querySelector<HTMLDetailsElement>(".first-use-guide__error .error-projection__details")!.open = true;
  await vi.waitFor(() => {
    expect(Math.abs(Number.parseFloat(panel.style.getPropertyValue("--first-use-guide-inset")) - footer.offsetHeight)).toBeLessThanOrEqual(1);
    expect(footer.offsetHeight).toBeGreaterThan(64);
  });
  expect(errorScroll.scrollHeight).toBeGreaterThan(errorScroll.clientHeight);
  const check = () => {
    const panelRect = panel.getBoundingClientRect();
    const footerRect = footer.getBoundingClientRect();
    const inset = footer.offsetHeight;
    const padding = Number.parseFloat(getComputedStyle(content).paddingTop);
    expect(Math.abs(Number.parseFloat(panel.style.getPropertyValue("--first-use-guide-inset")) - inset)).toBeLessThanOrEqual(1);
    expect(Math.abs(padding - (inset + 4))).toBeLessThanOrEqual(1);
    expect(Math.abs(content.clientHeight - panelRect.height)).toBeLessThanOrEqual(1);
    expect(inset * 2).toBeLessThan(panelRect.height);
    content.scrollTop = 0;
    const titleTop = document.querySelector("#first-use-guide-title")!.getBoundingClientRect().top;
    expect(Math.abs(titleTop - (panelRect.top + padding))).toBeLessThanOrEqual(1);
    expect(titleTop).toBeLessThan(footerRect.top);
    content.scrollTop = content.scrollHeight;
    const tail = document.querySelector("[data-agent-tail]")!.getBoundingClientRect();
    expect(tail.bottom).toBeLessThanOrEqual(footerRect.top);
    expect(footerRect.top - tail.bottom).toBeGreaterThanOrEqual(2);
    expect(Math.abs(footerRect.bottom - panelRect.bottom)).toBeLessThanOrEqual(1);
  };
  check();
  await page.viewport(1280, 560);
  await vi.waitFor(() => {
    expect(Math.abs(Number.parseFloat(panel.style.getPropertyValue("--first-use-guide-inset")) - footer.offsetHeight)).toBeLessThanOrEqual(1);
    expect(footer.getBoundingClientRect().height).toBeLessThan(221);
  });
  check();
});

test("a taller footer does not move the centered group off the card midline", async () => {
  await renderConfig({ step: "language", error: failure });
  document.querySelector<HTMLDetailsElement>(".first-use-guide__error .error-projection__details")!.open = true;
  const footer = document.querySelector<HTMLElement>(".first-use-guide__footer")!;
  await vi.waitFor(() => expect(footer.getBoundingClientRect().height).toBeGreaterThan(64));
  const card = document.querySelector(".first-use-guide__card")!.getBoundingClientRect();
  const cardMidline = (card.top + card.bottom) / 2;
  await vi.waitFor(() => expect(Math.abs(centerY(document.querySelector(".first-use-guide__body")!) - cardMidline)).toBeLessThanOrEqual(1));
});

test("narrow windows keep the language controls and navigation reachable", async () => {
  await page.viewport(700, 620);
  const rendered = await renderConfig({ step: "language" });
  const card = document.querySelector(".first-use-guide__card")!.getBoundingClientRect();
  const brand = document.querySelector(".first-use-guide__brand")!.getBoundingClientRect();
  expect(card.width - brand.width).toBeLessThanOrEqual(2);
  await page.getByRole("radio", { name: rendered.t.languageZh, exact: true }).click();
  expect(rendered.setLocale).toHaveBeenCalledWith("zh-CN");
  const next = page.getByRole("button", { name: rendered.t.nextGuide, exact: true }).element().getBoundingClientRect();
  expect(next.top).toBeGreaterThanOrEqual(0);
  expect(next.bottom).toBeLessThanOrEqual(window.innerHeight);
  await cleanupReact();
  await renderConfig({ step: "agent", agent: <div style={{ height: "1400px" }}>tail</div> });
  const content = document.querySelector<HTMLElement>(".first-use-guide__content")!;
  const footer = document.querySelector<HTMLElement>(".first-use-guide__footer")!.getBoundingClientRect();
  expect(content.scrollHeight).toBeGreaterThan(content.clientHeight);
  expect(footer.bottom).toBeLessThanOrEqual(window.innerHeight);
  content.scrollTop = content.scrollHeight;
  expect(content.scrollTop).toBeGreaterThan(0);
});

test("overview works before runtime and Agent setup, even at minimum width", async () => {
  await page.viewport(320, 540);
  const { t, onNext } = await renderConfig({ step: "concepts", nodeReady: false, agentReady: false });
  const bar = document.querySelector(".first-use-guide__steps")!;
  expect(bar.scrollWidth).toBeLessThanOrEqual(bar.clientWidth);
  expect(bar.getAttribute("aria-label")).toBe(t.firstUseGuideProgress(2, 4));
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  expect(onNext).toHaveBeenCalledTimes(1);
});

test("Node page shows the active entry, reveals candidates and continues when usable", async () => {
  const rendered = await renderConfig({ step: "node" });
  expect(document.body.textContent).toContain("/opt/node/bin/node");
  expect(document.body.textContent).toContain("v24.0.0");
  expect(document.querySelector(".first-use-guide__back")?.textContent).toBe(rendered.t.firstUseGuideBack);
  await page.getByRole("button", { name: rendered.t.firstUseGuideNodeChoose, exact: true }).click();
  const candidates = document.querySelectorAll<HTMLButtonElement>(".first-use-guide-node__candidates > button:not(.button-cmp)");
  expect(candidates).toHaveLength(2);
  candidates[1]!.click();
  expect(rendered.node.onSelect).toHaveBeenCalledWith("/usr/local/bin/node");
  await page.getByRole("button", { name: rendered.t.runtimeChoose, exact: true }).click();
  expect(rendered.node.onChoose).toHaveBeenCalledOnce();
  await page.getByRole("button", { name: rendered.t.firstUseGuideBack, exact: true }).click();
  expect(rendered.onBack).toHaveBeenCalledOnce();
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
  await page.getByRole("button", { name: rendered.t.firstUseGuideBack, exact: true }).click();
  expect(rendered.onBack).toHaveBeenCalledOnce();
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
  await page.getByRole("button", { name: notReady.t.firstUseGuideBack, exact: true }).click();
  expect(notReady.onBack).toHaveBeenCalledOnce();
  await cleanupReact();
  const ready = await renderConfig({ step: "agent", agentReady: true });
  await page.getByRole("button", { name: ready.t.firstUseGuideEnter, exact: true }).click();
  expect(ready.onNext).toHaveBeenCalledOnce();
});
