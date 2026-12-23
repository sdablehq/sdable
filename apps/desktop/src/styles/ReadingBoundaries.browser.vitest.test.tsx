import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import type { Channel } from "@tauri-apps/api/core";
import type { PreviewBrowserView } from "@sdable/preview-contracts/browser-protocol";
import { agentSessionFixture } from "../../../../quality/fixtures/data/domain-data";
import { assistantThreadFixtureProps } from "../../../../quality/fixtures/data/assistant-thread";
import { AgentIcon } from "../components/agent/AgentIcon";
import { BrandLockup } from "../components/ui/BrandLockup";
import { SUPPORTED_AGENT_IDS } from "../components/agent/agentCatalog";
import { AgentHistoryStatus } from "../features/chat/AgentHistoryStatus";
import { AssistantThread } from "../features/chat/AssistantThread";
import { FirstUseGuideConfig } from "../features/projects/FirstUseGuideConfig";
import { PreviewBrowserPanel } from "../features/projects/previewBrowser/PreviewBrowserPanel";
import { useAgentHistory } from "../features/projects/useAgentHistory";
import { locales } from "../i18n/locales";
import { appearanceVariables, defaultAppearance } from "../preferences/appearance";
import { createProjectStore } from "../state/project/projectStore";
import type { AgentEventPage } from "../types/session";
import "./app.scss";
import "./appearance.scss";
import "./button-surfaces.scss";
import "../features/projects/first-use-guide.scss";
import "../features/chat/assistantMessage.scss";

const root = document.documentElement;
const initialStyle = root.style.cssText;
const initialTheme = root.dataset.theme;
const t = locales["zh-CN"];

afterEach(async () => {
  await cleanup();
  clearMocks();
  root.style.cssText = initialStyle;
  if (initialTheme === undefined) delete root.dataset.theme;
  else root.dataset.theme = initialTheme;
});

function projectTheme(mode: "light" | "dark", uiSize = mode === "light" ? 12 : 14) {
  root.dataset.theme = mode;
  const variables = appearanceVariables({ ...defaultAppearance(), uiSize }, mode);
  for (const [name, value] of Object.entries(variables)) root.style.setProperty(name, value);
}

test("品牌字标独立于界面字体，山脚对齐字标底边，折叠后只显示图标", async () => {
  const view = await render(<BrandLockup placement="workspace" label={t.brand} />);
  const word = document.querySelector<HTMLElement>(".brand-lockup strong")!;
  const icon = document.querySelector<HTMLImageElement>(".brand-lockup img")!;
  const family = getComputedStyle(word).fontFamily;
  root.style.setProperty("--font-family-sans", "monospace");
  expect(getComputedStyle(word).fontFamily).toBe(family);
  const bounds = icon.getBoundingClientRect();
  expect(bounds.width).toBe(24);
  expect(word.getBoundingClientRect().left - bounds.right).toBeCloseTo(3);
  expect(word.getBoundingClientRect().bottom).toBeCloseTo(bounds.top + bounds.height * 220 / 256, 1);
  await view.rerender(<BrandLockup placement="workspace" label={t.brand} folded />);
  expect(word.checkVisibility()).toBe(false);
  expect(icon.alt).toBe(t.brand);
  expect(icon.checkVisibility()).toBe(true);
});

test("明暗外观下引导页显示 Sdable 和各登记 Agent 的原矢量", async () => {
  // SHA-256 prefixes over the registered viewBox and ordered path data.
  const artwork = {
    claude: "40ac6205bca84efe", codex: "864399217e3cea39", cursor: "6a46a4f6ed3ce0b0",
    deepseek: "d3a325ae95efcd93", opencode: "db164421580f7ad5", pi: "011aabea6e8bb3d9",
  };
  expect([...SUPPORTED_AGENT_IDS].sort()).toEqual(Object.keys(artwork).sort());
  const noop = () => {};
  projectTheme("light");
  await render(<FirstUseGuideConfig step="agent" locale="zh-CN" setLocale={noop} t={t}
    node={{ runtime: null, historical: false, refreshing: false, busy: false, error: null, onRefresh: noop, onSelect: noop, onChoose: noop }}
    agent={SUPPORTED_AGENT_IDS.map(id => <AgentIcon key={id} agent={id} className="agent-brand-icon--tab" />)}
    nodeReady agentReady saving={false} error={null} onNext={noop} onBack={noop} onSkip={noop} />);
  const logo = document.querySelector<HTMLImageElement>(".first-use-guide__brand img")!;
  await logo.decode();
  for (const mode of ["light", "dark"] as const) {
    projectTheme(mode);
    await expect.element(page.getByText("Sdable", { exact: true })).toBeVisible();
    expect(logo.src).toMatch(/\/assets\/icons\/brand\/sdable-mark-gradient-dark\.svg$/);
    expect(logo.naturalWidth).toBeGreaterThan(0);
    expect(logo.checkVisibility()).toBe(true);
    const marks = [];
    for (const id of SUPPORTED_AGENT_IDS) {
      const svg = document.querySelector<SVGSVGElement>(`.agent-brand-icon--${id} svg`)!;
      expect(svg.checkVisibility({ opacityProperty: true, visibilityProperty: true })).toBe(true);
      const paths = [...svg.querySelectorAll("path")];
      const source = [svg.getAttribute("viewBox"), ...paths.map(path => path.getAttribute("d"))].join("|");
      const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(source));
      const prefix = [...new Uint8Array(hash, 0, 8)].map(byte => byte.toString(16).padStart(2, "0")).join("");
      expect(prefix, id).toBe(artwork[id]);
      const bounds = svg.getBoundingClientRect();
      expect(Math.min(bounds.width, bounds.height)).toBeGreaterThan(0);
      for (const path of paths) expect(path.getTotalLength()).toBeGreaterThan(0);
      const fill = getComputedStyle(paths[0]!).fill;
      expect(fill).not.toBe("none");
      marks.push({ id, prefix, fill });
    }
    console.info("Sdable", mode, JSON.stringify(marks));
  }
});

test("历史读取失败保留第三方诊断，换主题后仍可重试原会话并逐字阅读历史", async () => {
  const session = agentSessionFixture({ id: "saved-session", projectId: "project", adapter: "codex",
    status: "connected", providerSessionId: "original", providerWorkspace: "/workspace", sessionSpace: "principles" });
  const projectScope = createProjectStore(session.projectId);
  const original = "旧记录 SDable / SDABLE / sdable / Sdable\nClaude Code  与 Codex <原文> & Pi";
  const diagnostic = "SDable::session/load  FAILED — sdable & OpenCode <第三方原文>";
  const rpcError = { code: -32603, message: diagnostic };
  const historyError = { code: 30101, message: diagnostic, data: { errorId: "external-read", context: { acp: { rpcError } } } };
  const read = vi.fn((_payload: unknown): AgentEventPage => {
    const common = { messageRevisions: {}, historySnapshotGeneration: 1, hasMore: false, beforeCursor: null,
      governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [] };
    if (read.mock.calls.length === 1) return { ...common, messages: [], historyError,
      history: { kind: "unavailable", reason: diagnostic, retryable: true } };
    return { ...common, history: { kind: "loaded" },
      messages: [{ eventId: "old", sequence: 1, kind: "userMessage", content: original, parts: [] }] };
  });
  mockIPC((command, args) => {
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "list_agent_events") return read(args);
    if (command === "read_session_realtime_snapshot") return { epoch: "local", sequence: 0, sessionId: session.id,
      changeId: null, queues: [], interactions: [], permissionAttention: [], connectionStates: {} };
    throw new Error(command);
  }, { shouldMockEvents: true });
  function Reader() {
    const history = useAgentHistory({ projectScope, session, enabled: true, refreshKey: "one",
      visibleSessionId: () => session.id, onGovernanceRead: async () => {} });
    return <AssistantThread {...assistantThreadFixtureProps({ sessionId: session.id, projectId: session.projectId,
      readOnly: true, events: history.events, hideEmptyHistory: true, historyContent: () =>
        <AgentHistoryStatus history={history.history} readError={history.readError} locale="zh-CN"
          governanceEvents={[]} onRetry={history.retry} /> })} />;
  }
  projectTheme("light");
  const { container } = await render(<Reader />);
  const retry = page.getByRole("button", { name: t.retry, exact: true });
  await expect.element(retry).toBeVisible();
  await userEvent.click(container.querySelector(".error-projection__details > summary")!);
  await userEvent.click(container.querySelector(".error-projection__raw > summary")!);
  for (const mode of ["light", "dark"] as const) {
    projectTheme(mode);
    const raw = container.querySelector(".error-projection__raw pre")!;
    expect(raw.checkVisibility()).toBe(true);
    expect(JSON.parse(raw.textContent!).context.acp.rpcError).toEqual(rpcError);
    expect(container.querySelector(".error-projection__detail-body > pre")?.textContent).toBe(diagnostic);
    expect(read).toHaveBeenCalledTimes(1);
  }
  await userEvent.click(retry);
  const body = () => container.querySelector(".assistant-message__user-content");
  await vi.waitFor(() => expect(body()?.textContent).toBe(original));
  projectTheme("light");
  expect(body()?.textContent).toBe(original);
  expect(container.querySelector(".agent-history__notice")).toBeNull();
  expect(read).toHaveBeenCalledTimes(2);
  expect(read).toHaveBeenLastCalledWith(expect.objectContaining({ sessionId: session.id, retryHistory: true }));
  console.info("history retry", session.id, read.mock.calls.length, JSON.stringify({ diagnostic, original }));
});

test("PreviewBrowserPanel 离线显示独立文档，切换外观保留页面样式与原帧，单独量取宿主输入代理", async () => {
  projectTheme("light");
  const frame = document.createElement("iframe");
  frame.style.cssText = "display:block;width:360px;height:240px;border:0";
  frame.srcdoc = `<style>body{margin:0;background:#473582}button{font:23px serif;color:#612312;background:#e9ea30;border-radius:17px}
    div{height:90px;overflow:auto;scrollbar-width:thin}</style>
    <button class="button-cmp">Preview</button><div class="preview-browser__tabs">${"独立页面<br>".repeat(20)}</div>`;
  document.body.append(frame);
  try {
    await vi.waitFor(() => expect(frame.contentDocument?.querySelector("button")).toBeTruthy());
    const pageStyle = () => {
      const button = getComputedStyle(frame.contentDocument!.querySelector("button")!);
      const scroll = frame.contentDocument!.querySelector("div")!;
      expect(scroll.scrollHeight).toBeGreaterThan(scroll.clientHeight);
      return [button.fontSize, button.color, button.backgroundColor, button.borderRadius, getComputedStyle(scroll).scrollbarWidth];
    };
    const snapshot = () => page.screenshot({ element: frame, type: "jpeg", save: false });
    const jpeg = await snapshot();
    expect(jpeg.startsWith("/9j/")).toBe(true);
    const view: PreviewBrowserView = { pageId: "local", viewRevision: 1, url: "about:srcdoc",
      viewport: { width: 360, height: 240 }, tabs: [{ id: "local", title: "Preview", url: "about:srcdoc", selected: true }],
      frame: { data: jpeg, mimeType: "image/jpeg", sequence: 1, timestamp: 1 } };
    mockIPC((command, args) => {
      if (command === "begin_preview_view") return "local-lease";
      if (command === "open_preview_browser") return view;
      if (command === "subscribe_preview_browser_view") {
        (args as { onView: Channel }).onView.onmessage({ kind: "view", delivery: 1, view });
        return;
      }
      if (command === "settle_preview_browser_delivery" || command === "end_preview_activity") return;
      throw new Error(command);
    });
    const { container } = await render(<div style={{ display: "flex", width: 360, height: 300 }}>
      <PreviewBrowserPanel projectId="local" attemptId="local" serviceId="offline" locale="zh-CN"
        activityKnown automationBusy={false} takeoverPending={false} visible />
    </div>);
    const image = page.getByRole("img", { name: "当前页面实时画面" });
    await expect.element(image).toBeVisible();
    const rendered = container.querySelector("img")!;
    await rendered.decode();
    expect(rendered.src === `data:image/jpeg;base64,${jpeg}`).toBe(true);
    const pixels = async () => {
      const shot = new Image();
      shot.src = "data:image/png;base64," + await page.screenshot({ element: rendered, save: false });
      await shot.decode();
      // Element screenshots round the clip outwards. Only compare the 360 × 240 display area.
      const { width, height } = view.viewport;
      expect([rendered.clientWidth, rendered.clientHeight]).toEqual([width, height]);
      const ctx = new OffscreenCanvas(width, height).getContext("2d")!;
      ctx.drawImage(shot, 0, 0);
      return ctx.getImageData(0, 0, width, height).data;
    };
    const toolbar = () => getComputedStyle(container.querySelector(".preview-browser__toolbar input")!).backgroundColor;
    const expected = ["23px", "rgb(97, 35, 18)", "rgb(233, 234, 48)", "17px", "thin"];
    for (const size of [12, 14]) {
      projectTheme("light", size);
      const light = toolbar();
      expect(pageStyle()).toEqual(expected);
      expect(await snapshot() === jpeg).toBe(true);
      const before = await pixels();
      projectTheme("dark", size);
      expect(toolbar()).not.toBe(light);
      expect(pageStyle()).toEqual(expected);
      expect(await snapshot() === jpeg).toBe(true);
      const after = await pixels();
      const proxy = container.querySelector<HTMLElement>(".preview-browser__input-proxy")!;
      expect([proxy.offsetWidth, proxy.offsetHeight]).toEqual([2, 20]);
      let hostDelta = 0;
      let pageDelta = 0;
      for (let i = 0; i < before.length; i++) {
        if (before[i] === after[i]) continue;
        const x = Math.floor(i / 4) % view.viewport.width - proxy.offsetLeft;
        const y = Math.floor(i / 4 / view.viewport.width) - proxy.offsetTop;
        const delta = Math.abs(before[i]! - after[i]!);
        if (x >= 0 && x < proxy.offsetWidth && y >= 0 && y < proxy.offsetHeight) hostDelta = Math.max(hostDelta, delta);
        else pageDelta = Math.max(pageDelta, delta);
      }
      console.info("PreviewBrowserPanel", JSON.stringify({ size, light, dark: toolbar(), page: pageStyle(), pageDelta, hostDelta }));
      expect(pageDelta).toBe(0);
      expect(hostDelta).toBeLessThanOrEqual(3);
    }
  } finally { frame.remove(); }
});
