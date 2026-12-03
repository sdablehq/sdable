import { randomUUID } from 'node:crypto';
import { createRequire } from 'node:module';
import { lstat, mkdir, readFile, writeFile } from 'node:fs/promises';
import { basename, dirname, join } from 'node:path';
import { createConnection } from '@playwright/mcp';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { InMemoryTransport } from '@modelcontextprotocol/sdk/inMemory.js';
import { CallToolResultSchema, type CallToolResult } from '@modelcontextprotocol/sdk/types.js';
import type {
  PreviewBrowserFrame,
  PreviewBrowserInput,
  PreviewBrowserInputResult,
  PreviewBrowserTab,
  PreviewBrowserTarget,
  PreviewBrowserView,
} from '@sdable/preview-contracts/browser-protocol';
import { appendHandlingError, errorDiagnostics, errorMessage, hasErrorCode } from '@sdable/node-operations/error-diagnostics';

interface BrowserConnection { client: Client; close: () => Promise<void> }
class CurrentPageProofLag extends Error {}
type BrowserContext = Awaited<ReturnType<NonNullable<Parameters<typeof createConnection>[1]>>>;
type Page = ReturnType<BrowserContext['pages']>[number];
type Browser = NonNullable<ReturnType<BrowserContext['browser']>>;
interface TabEntry { index: number; title: string; url: string; selected: boolean }
interface CurrentPage { page: Page; view: PreviewBrowserView }
type EventSink = (event: { event: 'view'; view: PreviewBrowserView } | { event: 'unavailable'; error: string; diagnostics?: unknown }) => void;

const require = createRequire(import.meta.url);
const mcpRequire = createRequire(require.resolve('@playwright/mcp'));
const { chromium } = mcpRequire('playwright') as {
  chromium: { launch(options?: { headless?: boolean; executablePath?: string }): Promise<Browser> },
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}
function transportError(error: unknown): Error & { previewTransportFailed: true } {
  const failure = error instanceof Error ? error : new Error(String(error));
  return Object.assign(failure, { previewTransportFailed: true as const });
}
export function isTransportError(error: unknown): error is Error & { previewTransportFailed: true } {
  return error instanceof Error && 'previewTransportFailed' in error && error.previewTransportFailed === true;
}

export const excludedTools = new Set<string>([
  'browser_close', 'browser_install', 'browser_run_code', 'browser_run_code_unsafe',
  'browser_file_upload', 'browser_drop',
]);

export async function browserConnection(context?: BrowserContext, outputDir?: string): Promise<BrowserConnection> {
  const server = await createConnection({
    browser: { browserName: 'chromium', isolated: !context },
    capabilities: ['core', 'vision'], imageResponses: 'allow', ...(outputDir ? { outputDir } : {}),
    timeouts: { action: 10000, navigation: 30000 },
  }, context ? async () => context : undefined);
  const client = new Client({ name: 'sdable-preview', version: '1.0.0' });
  const [a, b] = InMemoryTransport.createLinkedPair();
  try {
    await server.connect(b);
    await client.connect(a);
  } catch (error) {
    await client.close().catch(() => {});
    await server.close().catch(() => {});
    throw error;
  }
  return { client, close: async () => { await client.close(); await server.close(); } };
}

function tabsFromMcp(result: CallToolResult): TabEntry[] {
  const text = result.content.filter(item => item.type === 'text').map(item => item.text).join('\n');
  const header = '### Result\n';
  const start = text.indexOf(header);
  if (start < 0) throw new Error('Playwright MCP returned no tab list');
  const section = text.slice(start + header.length).split('\n### ')[0] ?? '';
  if (section.trim() === 'No open tabs. Navigate to a URL to create one.') return [];
  const tabs: TabEntry[] = [];
  for (const line of section.split('\n').filter(Boolean)) {
    const match = /^- (\d+):( \(current\))? \[(.*)\]\((.*)\)(?: \[crashed\])?$/.exec(line);
    if (!match) throw new Error('Playwright MCP tab list has an unknown format');
    const index = Number(match[1]);
    if (index !== tabs.length) throw new Error('Playwright MCP tab indices are discontinuous');
    tabs.push({ index, selected: !!match[2], title: match[3] ?? '', url: match[4] ?? '' });
  }
  if (tabs.length && tabs.filter(tab => tab.selected).length !== 1) throw new Error('Playwright MCP has no unique current tab');
  return tabs;
}

export class PreviewBrowserOwner {
  private readonly browser: Browser;
  private readonly context: BrowserContext;
  private readonly endpoint: string;
  private readonly outputDir: string;
  private readonly binding: string;
  private readonly emit: EventSink;
  private readonly pageIds = new WeakMap<Page, string>();
  private readonly navigationEpoch = new WeakMap<Page, number>();
  private readonly crashed = new WeakSet<Page>();
  private readonly heldKeys = new Map<Page, Set<string>>();
  private readonly heldButtons = new Map<Page, Set<'left' | 'middle' | 'right'>>();
  private targetChangeEpoch = 0;
  private releasedTargetChangeEpoch = 0;
  private connection?: BrowserConnection;
  private allowed = new Set<string>();
  private pendingNonce: string | undefined;
  private probedPage: Page | undefined;
  private current: CurrentPage | undefined;
  private awaitingNeighbor = false;
  private signature = '';
  private viewRevision = 0;
  private observationRevision = 0;
  private frameSequence = 0;
  private frameGeneration = 0;
  private framePage: Page | undefined;
  private frameViewRevision = 0;
  private latestFrame: PreviewBrowserFrame | undefined;
  private pendingFrame: PreviewBrowserFrame | undefined;
  private frameTimer: NodeJS.Timeout | undefined;
  private lastFrameSentAt = 0;
  private closed = false;
  private queue: Promise<void> = Promise.resolve();

  private constructor(browser: Browser, context: BrowserContext, endpoint: string, outputDir: string, emit: EventSink) {
    this.browser = browser;
    this.context = context;
    this.endpoint = endpoint;
    this.outputDir = outputDir;
    this.emit = emit;
    this.binding = '__sdablePreviewPage_' + randomUUID().replaceAll('-', '');
  }

  static async start(endpoint: string, outputDir: string, executablePath: string | undefined, emit: EventSink): Promise<PreviewBrowserOwner> {
    const browser = await chromium.launch({ headless: true, ...(executablePath ? { executablePath } : {}) });
    try {
      const context = await browser.newContext({ viewport: { width: 1440, height: 960 }, deviceScaleFactor: 1 });
      const owner = new PreviewBrowserOwner(browser, context, endpoint, outputDir, emit);
      try { await owner.initialize(); return owner; }
      catch (error) { await owner.close(); throw error; }
    } catch (error) {
      await browser.close().catch(() => {});
      throw error;
    }
  }

  private async initialize(): Promise<void> {
    await this.context.exposeBinding(this.binding, ({ page, frame }, nonce: unknown) => {
      if (frame !== page.mainFrame() || nonce !== this.pendingNonce) return null;
      this.probedPage = page;
      return nonce;
    });
    this.context.on('page', page => this.watchPage(page));
    this.context.on('close', () => { if (!this.closed) this.unavailable(new Error('Preview browser context closed')); });
    this.browser.on('disconnected', () => { if (!this.closed) this.unavailable(new Error('Preview browser disconnected')); });
    const page = await this.context.newPage();
    await page.goto(this.endpoint, { waitUntil: 'domcontentloaded' });
    this.connection = await browserConnection(this.context, this.outputDir);
    this.allowed = new Set((await this.connection.client.listTools()).tools
      .filter(tool => !excludedTools.has(tool.name)).map(tool => tool.name));
    await this.refresh();
  }

  private watchPage(page: Page): void {
    this.pageIds.set(page, randomUUID());
    page.on('crash', () => { this.crashed.add(page); this.unavailable(new Error('Preview page crashed')); });
    page.on('close', () => {
      this.heldKeys.delete(page);
      this.heldButtons.delete(page);
      this.targetChangeEpoch++;
      this.invalidateCurrent(page);
      this.scheduleRefresh();
    });
    page.on('framenavigated', frame => {
      if (frame !== page.mainFrame()) return;
      this.navigationEpoch.set(page, (this.navigationEpoch.get(page) ?? 0) + 1);
      this.targetChangeEpoch++;
      this.invalidateCurrent(page);
      this.scheduleRefresh();
    });
    this.targetChangeEpoch++;
    if (this.current) this.invalidateCurrent(this.current.page);
    this.scheduleRefresh();
  }

  private invalidateCurrent(changedPage: Page): void {
    if (!this.current) return;
    this.frameGeneration++;
    this.pendingFrame = undefined;
    this.latestFrame = undefined;
    this.viewRevision++;
    this.signature = '';
    const previous = this.current;
    if (changedPage.isClosed() && previous.page === changedPage) {
      const survivor = this.context.pages().some(page => page !== changedPage && !page.isClosed() && !this.crashed.has(page));
      if (!survivor) {
        this.unavailable(new Error('Preview current Page closed'));
        return;
      }
      this.awaitingNeighbor = true;
    }
    const view: PreviewBrowserView = {
      ...previous.view, url: previous.page.isClosed() ? previous.view.url : previous.page.url(), viewRevision: this.viewRevision,
      tabs: previous.view.tabs.map(tab => ({ ...tab, id: `${this.viewRevision}:${tab.id.split(':')[1]}` })),
    };
    delete view.frame;
    this.current = { page: previous.page, view };
    this.emit({ event: 'view', view });
  }

  private scheduleRefresh(): void {
    if (this.closed || !this.connection) return;
    void this.enqueue(async () => {
      try { await this.refresh(); }
      catch (error) { this.unavailable(error); }
    });
  }

  enqueue<T>(operation: () => Promise<T>): Promise<T> {
    const result = this.queue.then(operation, operation);
    this.queue = result.then(() => {}, () => {});
    return result;
  }

  private unavailable(error: unknown): void {
    this.current = undefined;
    this.awaitingNeighbor = false;
    this.signature = '';
    this.frameGeneration++;
    const old = this.framePage;
    this.framePage = undefined;
    if (old) void old.screencast.stop().catch(() => {});
    this.pendingFrame = undefined;
    this.latestFrame = undefined;
    this.emit({ event: 'unavailable', error: errorMessage(error), diagnostics: errorDiagnostics(error) });
  }

  private async call(name: string, args: Record<string, unknown>): Promise<CallToolResult> {
    if (!this.connection) throw new Error('Preview browser MCP connection is unavailable');
    let result: CallToolResult;
    try {
      const response = await this.connection.client.callTool({ name, arguments: args }, undefined, { timeout: 45000 });
      result = CallToolResultSchema.parse(response);
    } catch (error) { throw transportError(error); }
    return result;
  }

  private async callForPage(name: string, args: Record<string, unknown>): Promise<CallToolResult> {
    const result = await this.call(name, args);
    if (result.isError) throw new Error(result.content.filter(item => item.type === 'text').map(item => item.text).join('\n'));
    return result;
  }

  private async mcpCurrentPage(): Promise<Page> {
    if (!this.context.pages().length) throw new Error('Preview has no open page; request a new view to recover');
    if (this.context.pages().some(page => this.crashed.has(page))) throw new Error('Preview page crashed; restart the browser target');
    let retryDeadline = 0;
    for (;;) {
      const nonce = randomUUID();
      this.pendingNonce = nonce;
      this.probedPage = undefined;
      try {
        const result = await this.callForPage('browser_evaluate', {
          function: `async () => window[${JSON.stringify(this.binding)}](${JSON.stringify(nonce)})`,
        });
        if (!result.content.some(item => item.type === 'text' && item.text.includes(nonce)))
          throw new Error('MCP did not return the current-page proof');
        const page = this.getProbedPage();
        if (!page || page.isClosed())
          throw new CurrentPageProofLag('MCP current Page could not be matched to the owned context');
        if (page.context() !== this.context)
          throw new Error('MCP current Page is outside the owned context');
        return page;
      } catch (error) {
        if (!(error instanceof CurrentPageProofLag) || !this.awaitingNeighbor
          || !this.context.pages().some(page => !page.isClosed() && !this.crashed.has(page))) throw error;
        if (!retryDeadline) retryDeadline = Date.now() + 1500;
        if (Date.now() >= retryDeadline) throw error;
      } finally {
        this.pendingNonce = undefined;
        this.probedPage = undefined;
      }
      await new Promise(resolve => setTimeout(resolve, 50));
    }
  }

  private getProbedPage(): Page | undefined { return this.probedPage; }

  private async refresh(allowRecovery = false): Promise<PreviewBrowserView> {
    await this.releaseForTargetChange();
    if (!this.browser.isConnected()) throw new Error('Preview browser is disconnected');
    if (!this.context.pages().length) {
      if (!allowRecovery) throw new Error('Preview has no open page; request a new view to recover');
      await this.callForPage('browser_tabs', { action: 'new', url: this.endpoint });
    }
    const page = await this.mcpCurrentPage();
    const tabs = tabsFromMcp(await this.callForPage('browser_tabs', { action: 'list' }));
    const pageId = this.pageIds.get(page);
    if (!pageId) throw new Error('MCP selected a Page without an owned identity');
    const viewport = page.viewportSize();
    if (!viewport) throw new Error('Preview Page has no viewport');
    const url = page.url();
    const signature = JSON.stringify({ pageId, url, viewport, tabs });
    if (signature !== this.signature) {
      this.signature = signature;
      this.viewRevision++;
      this.latestFrame = undefined;
    }
    const view: PreviewBrowserView = {
      pageId, viewRevision: this.viewRevision, url, viewport,
      tabs: tabs.map((tab): PreviewBrowserTab => ({
        id: `${this.viewRevision}:${tab.index}`, title: tab.title, url: tab.url, selected: tab.selected,
      })),
      ...(this.latestFrame ? { frame: this.latestFrame } : {}),
    };
    this.current = { page, view };
    await this.startFrames(page);
    this.awaitingNeighbor = false;
    this.emit({ event: 'view', view });
    return view;
  }

  private async startFrames(page: Page): Promise<void> {
    if (this.framePage === page && this.frameViewRevision === this.viewRevision && !this.closed) return;
    this.frameGeneration++;
    const generation = this.frameGeneration;
    const old = this.framePage;
    this.framePage = undefined;
    if (old) await old.screencast.stop().catch(() => {});
    await page.screencast.start({ onFrame: ({ data, timestamp }) => {
      if (this.closed || this.frameGeneration !== generation || this.current?.page !== page) return;
      this.pendingFrame = { data: data.toString('base64'), mimeType: 'image/jpeg', sequence: ++this.frameSequence, timestamp };
      this.scheduleFrame();
    } });
    this.framePage = page;
    this.frameViewRevision = this.viewRevision;
  }

  private scheduleFrame(): void {
    if (this.frameTimer || !this.pendingFrame) return;
    this.frameTimer = setTimeout(() => {
      this.frameTimer = undefined;
      const frame = this.pendingFrame;
      this.pendingFrame = undefined;
      if (!frame || !this.current || process.stdout.writableNeedDrain || process.stdout.writableLength > 262144) return;
      const now = Date.now();
      if (now - this.lastFrameSentAt < 120) { this.pendingFrame = frame; this.scheduleFrame(); return; }
      this.lastFrameSentAt = now;
      this.latestFrame = frame;
      this.emit({ event: 'view', view: { ...this.current.view, frame } });
    }, Math.max(0, 120 - (Date.now() - this.lastFrameSentAt)));
  }

  private requireTarget(target: PreviewBrowserTarget): CurrentPage {
    const current = this.current;
    if (!current || current.page.isClosed()) throw new Error('Preview has no current Page');
    if (target.pageId !== current.view.pageId || target.viewRevision !== current.view.viewRevision
      || current.page.url() !== current.view.url
      || JSON.stringify(current.page.viewportSize()) !== JSON.stringify(current.view.viewport))
      throw new Error('Preview page or viewport changed; observe again before input');
    return current;
  }

  async view(): Promise<PreviewBrowserView> { return this.refresh(true); }

  private async screenshot(outputPath: string, view: PreviewBrowserView): Promise<{ outputPath: string; url: string; revision: number; targetObservation: { pageId: string; viewRevision: number; observedAtMs: number } }> {
    if (typeof outputPath !== 'string' || !outputPath) throw new Error('Preview observation output path is missing');
    const { page } = this.requireTarget(view);
    const navigationEpoch = this.navigationEpoch.get(page) ?? 0;
    const png = await page.screenshot({ type: 'png', fullPage: false });
    if (page.isClosed() || this.current?.page !== page || page.url() !== view.url || (this.navigationEpoch.get(page) ?? 0) !== navigationEpoch)
      throw new Error('Preview page changed during observation');
    await mkdir(dirname(outputPath), { recursive: true });
    await writeFile(outputPath, png);
    return {
      outputPath, url: view.url, revision: ++this.observationRevision,
      targetObservation: { pageId: view.pageId, viewRevision: view.viewRevision, observedAtMs: Date.now() },
    };
  }

  async observe(outputPath: string): Promise<{ outputPath: string; url: string; revision: number; targetObservation: { pageId: string; viewRevision: number; observedAtMs: number } }> {
    await this.releaseHumanInput();
    this.releasedTargetChangeEpoch = this.targetChangeEpoch;
    return this.screenshot(outputPath, await this.refresh());
  }

  async capture(outputPath: string): Promise<{ outputPath: string; url: string; revision: number; targetObservation: { pageId: string; viewRevision: number; observedAtMs: number } }> {
    const current = this.current;
    if (!current || current.page.isClosed() || current.page.url() !== current.view.url)
      throw new Error('Preview Capture needs an existing current Page');
    const view = await this.refresh();
    if (view.pageId !== current.view.pageId || view.url !== current.view.url)
      throw new Error('Preview Page changed before Capture');
    return this.screenshot(outputPath, view);
  }

  async tool(name: string, argumentsValue: unknown): Promise<CallToolResult> {
    await this.releaseForTargetChange();
    if (this.awaitingNeighbor) await this.refresh();
    if (!this.allowed.has(name)) throw new Error('Unsupported Preview browser request');
    if (!this.context.pages().length) throw new Error('Preview has no open page; request a new view to recover');
    const args: Record<string, unknown> = isRecord(argumentsValue) ? { ...argumentsValue } : {};
    let outputFile: string | undefined;
    if (args.filename !== undefined) {
      if (typeof args.filename !== 'string' || !args.filename || args.filename === '.' || args.filename === '..' || basename(args.filename) !== args.filename || args.filename.includes('\\'))
        throw new Error('Preview filename must be a plain file name inside this instance');
      outputFile = join(this.outputDir, args.filename);
      const metadata = await lstat(outputFile).catch(error => { if (!hasErrorCode(error, 'ENOENT')) throw error; return undefined; });
      if (metadata?.isSymbolicLink()) throw new Error('Preview output cannot replace a symbolic link');
      args.filename = outputFile;
    }
    let result: CallToolResult;
    try {
      result = await this.call(name, args);
      if (!result.isError && name === 'browser_take_screenshot' && outputFile && !result.content.some(item => item.type === 'image'))
        result.content.push({ type: 'image', data: (await readFile(outputFile)).toString('base64'), mimeType: args.type === 'jpeg' ? 'image/jpeg' : 'image/png' });
    } finally {
      try { await this.refresh(); }
      catch (error) { this.unavailable(error); }
    }
    return result;
  }

  private async clipboard(page: Page, kind: 'copy' | 'cut' | 'paste', text?: string): Promise<string | undefined> {
    const url = new URL(page.url());
    if (url.origin === 'null') throw new Error('Clipboard input requires a page with an origin');
    let primary: unknown;
    try {
      await this.context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: url.origin });
      if (kind === 'paste') {
        await page.evaluate(value => (navigator as unknown as { clipboard: { writeText(value: string): Promise<void> } }).clipboard.writeText(value), text ?? '');
        await page.keyboard.press('ControlOrMeta+V');
        return;
      }
      await page.keyboard.press(kind === 'copy' ? 'ControlOrMeta+C' : 'ControlOrMeta+X');
      return await page.evaluate(() => (navigator as unknown as { clipboard: { readText(): Promise<string> } }).clipboard.readText());
    } catch (error) { primary = error; throw error; }
    finally {
      try { await this.context.clearPermissions(); }
      catch (handling) {
        if (primary !== undefined) appendHandlingError(primary, handling);
        else throw handling;
      }
    }
  }

  private rememberHeld<T>(held: Map<Page, Set<T>>, page: Page, value: T): void {
    let values = held.get(page);
    if (!values) { values = new Set<T>(); held.set(page, values); }
    values.add(value);
  }

  private async releaseHumanInput(): Promise<void> {
    let primary: unknown;
    const release = async <T extends string>(page: Page, value: T, up: () => Promise<void>, held: Map<Page, Set<T>>): Promise<void> => {
      if (page.isClosed()) { held.delete(page); return; }
      try {
        await up();
        const values = held.get(page);
        values?.delete(value);
        if (!values?.size) held.delete(page);
      } catch (error) {
        primary = primary === undefined ? error : appendHandlingError(primary, error);
      }
    };
    for (const [page, keys] of this.heldKeys) {
      for (const key of [...keys]) await release(page, key, () => page.keyboard.up(key), this.heldKeys);
    }
    for (const [page, buttons] of this.heldButtons) {
      for (const button of [...buttons]) await release(page, button, () => page.mouse.up({ button }), this.heldButtons);
    }
    if (primary !== undefined) throw primary;
  }

  private async releaseForTargetChange(): Promise<void> {
    if (this.releasedTargetChangeEpoch === this.targetChangeEpoch) return;
    await this.releaseHumanInput();
    this.releasedTargetChangeEpoch = this.targetChangeEpoch;
  }

  async humanInput(target: PreviewBrowserTarget, input: PreviewBrowserInput): Promise<PreviewBrowserInputResult> {
    if (this.releasedTargetChangeEpoch !== this.targetChangeEpoch) await this.refresh();
    const { page } = this.requireTarget(target);
    let clipboardText: string | undefined;
    let refreshNeeded = false;
    switch (input.kind) {
      case 'mouseMove': await page.mouse.move(input.x, input.y); break;
      case 'mouseDown':
      case 'mouseUp':
        await page.mouse.move(input.x, input.y);
        if (input.kind === 'mouseDown') this.rememberHeld(this.heldButtons, page, input.button);
        await page.mouse[input.kind === 'mouseDown' ? 'down' : 'up']({ button: input.button, ...(input.clickCount ? { clickCount: input.clickCount } : {}) });
        if (input.kind === 'mouseUp') {
          const buttons = this.heldButtons.get(page);
          buttons?.delete(input.button);
          if (!buttons?.size) this.heldButtons.delete(page);
        }
        break;
      case 'wheel': await page.mouse.wheel(input.deltaX, input.deltaY); break;
      case 'keyDown': this.rememberHeld(this.heldKeys, page, input.key); await page.keyboard.down(input.key); break;
      case 'keyUp': {
        await page.keyboard.up(input.key);
        const keys = this.heldKeys.get(page);
        keys?.delete(input.key);
        if (!keys?.size) this.heldKeys.delete(page);
        break;
      }
      case 'insertText': await page.keyboard.insertText(input.text); break;
      case 'releaseInput': await this.releaseHumanInput(); refreshNeeded = true; break;
      case 'copy':
      case 'cut': clipboardText = await this.clipboard(page, input.kind); break;
      case 'paste': await this.clipboard(page, 'paste', input.text); break;
      case 'navigate': await page.goto(input.url, { waitUntil: 'domcontentloaded' }); refreshNeeded = true; break;
      case 'reload': await page.reload({ waitUntil: 'domcontentloaded' }); refreshNeeded = true; break;
      case 'selectTab': {
        const tab = this.current?.view.tabs.find(tab => tab.id === input.id);
        if (!tab) throw new Error('Preview tab list changed; observe again before selection');
        const index = Number(input.id.split(':')[1]);
        if (!Number.isInteger(index) || index < 0) throw new Error('Invalid Preview tab token');
        await this.callForPage('browser_tabs', { action: 'select', index });
        refreshNeeded = true;
        break;
      }
      case 'viewport': await page.setViewportSize({ width: input.width, height: input.height }); refreshNeeded = true; break;
    }
    const view = !refreshNeeded && this.current && this.current.page === page && this.current.view.viewRevision === target.viewRevision
      ? this.current.view : await this.refresh();
    return { view, ...(clipboardText !== undefined ? { clipboardText } : {}) };
  }

  async close(): Promise<void> {
    if (this.closed) return;
    this.closed = true;
    if (this.frameTimer) clearTimeout(this.frameTimer);
    this.pendingFrame = undefined;
    if (this.framePage) await this.framePage.screencast.stop().catch(() => {});
    await this.connection?.close().catch(() => {});
    await this.context.close().catch(() => {});
    await this.browser.close().catch(() => {});
  }
}
