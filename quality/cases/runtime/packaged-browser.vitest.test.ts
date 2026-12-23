import { beforeAll, afterAll, test, vi } from "vitest";
import { productMaterialFromEnvironment } from '../../material-inputs/product-materials.ts';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { once } from 'node:events';
import { mkdtemp, readFile, rm, symlink } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import type { AddressInfo } from 'node:net';
import type { ChildProcessWithoutNullStreams } from 'node:child_process';
import type { PreviewBrowserInput, PreviewBrowserView } from '@sdable/preview-contracts/browser-protocol';
import { isRecord } from '../../contracts/value.ts';

let root: string;
beforeAll(async () => {
  root = await mkdtemp(join(tmpdir(), 'sdable-browser-e2e-'));
  await once(server.listen(0, '127.0.0.1'), "listening");
});
const server = createServer((req, res) => {
  res.setHeader('content-type', 'text/html');
  res.end(`<html><body style="min-height:2400px"><h1>${req.url?.startsWith('/a') ? 'Alpha' : 'Beta'}</h1><p id="selectable">Select these words by dragging across the text.</p><button id="increment" onclick="localStorage.count=Number(localStorage.count||0)+1;this.textContent=localStorage.count">Increment</button><button id="open-popup" onclick="window.popupOpenCount=(window.popupOpenCount||0)+1;window.open('/popup','_blank')">Open popup</button><input id="message" oncopy="window.copyCount=(window.copyCount||0)+1" oncut="window.cutCount=(window.cutCount||0)+1" onpaste="window.pasteCount=(window.pasteCount||0)+1"><script>document.addEventListener('keyup',e=>window.keyUpCount=(window.keyUpCount||0)+1);document.addEventListener('mouseup',e=>window.mouseUpCount=(window.mouseUpCount||0)+1);document.addEventListener('keydown',e=>{if(e.key==='a')window.agentShift=e.shiftKey;if(e.key==='Shift'&&location.search==='?same-nav'&&!sessionStorage.sameNav){sessionStorage.sameNav='1';location.replace(location.href)}})</script></body></html>`);
});
const children: ChildProcessWithoutNullStreams[] = [];
const url = (id: string) => `http://127.0.0.1:${(server.address() as AddressInfo).port}/${id}`;

function worker(id: string) {
  const child = spawn(process.execPath, [resolve(productMaterialFromEnvironment('preview-web').paths.stage!, 'capture/browser.mjs'), url(id), join(root, id)], {
    env: { ...process.env, PLAYWRIGHT_BROWSERS_PATH: '0' }, stdio: ['pipe', 'pipe', 'pipe'],
  });
  children.push(child);
  let errors = '';
  child.stderr.on('data', bytes => { errors += bytes; });
  const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  const events: Record<string, unknown>[] = [];
  async function next(): Promise<Record<string, unknown>> {
    const line = await lines.next();
    assert.equal(line.done, false, errors);
    const value: unknown = JSON.parse(line.value);
    assert.ok(isRecord(value));
    assert.equal(value.protocolVersion, 1);
    return value;
  }
  return {
    child, events,
    async request(request: Record<string, unknown>): Promise<unknown> {
      const requestError = new Error();
      child.stdin.write(JSON.stringify(request) + '\n');
      const response = (async () => {
        for (;;) {
          const message = await next();
          if ('event' in message) { events.push(message); continue; }
          if (message.error) {
            requestError.message = `${request.name ?? request.kind}: ${message.error}`;
            throw requestError;
          }
          assert.ok('result' in message, JSON.stringify(message));
          return message;
        }
      })();
      return (await vi.waitUntil(() => response, { timeout: 60000 })).result;
    },
    async waitView(predicate: (value: PreviewBrowserView) => boolean, timeout: number): Promise<PreviewBrowserView> {
      const matches = (event: Record<string, unknown>) => event.event === 'view' && isRecord(event.view)
        && predicate(event.view as unknown as PreviewBrowserView);
      const existing = events.find(matches);
      if (existing) return existing.view as unknown as PreviewBrowserView;
      const pending = (async () => {
        for (;;) {
          const message = await next();
          if (matches(message))
            return message.view as unknown as PreviewBrowserView;
          if ('event' in message) events.push(message);
        }
      })();
      return vi.waitUntil(() => pending, { timeout });
    },
    async frame(pageId?: string, afterSequence = 0): Promise<PreviewBrowserView> {
      return this.waitView(view => (pageId === undefined || view.pageId === pageId)
        && typeof view.frame?.sequence === 'number' && view.frame.sequence > afterSequence, 10000);
    },
  };
}
type Worker = ReturnType<typeof worker>;
function view(value: unknown): PreviewBrowserView {
  assert.ok(isRecord(value) && typeof value.pageId === 'string' && typeof value.viewRevision === 'number');
  return value as unknown as PreviewBrowserView;
}
async function human(w: Worker, target: PreviewBrowserView, input: PreviewBrowserInput) {
  return w.request({ kind: 'humanInput', target: { pageId: target.pageId, viewRevision: target.viewRevision }, input }) as Promise<{ view: PreviewBrowserView; clipboardText?: string }>;
}
const call = (w: Worker, name: string, args: Record<string, unknown>) =>
  w.request({ kind: 'tool', name, arguments: args });
function evaluated(value: unknown): unknown {
  assert.ok(isRecord(value) && Array.isArray(value.content));
  const text = value.content.filter((part: unknown) => isRecord(part) && part.type === 'text').map((part: any) => part.text).join('\n');
  const match = /### Result\n([\s\S]*?)(?=\n### |$)/.exec(text);
  assert.ok(match, text);
  return JSON.parse(match[1]!);
}
const evaluate = async (w: Worker, expression: string) => evaluated(await call(w, 'browser_evaluate', { function: expression }));

async function wheelAndRead(w: Worker, target: PreviewBrowserView, deltaY: number) {
  // Measure the actual wheel-to-scroll latency in the target page. A single
  // browser_evaluate round trip can take longer than the scroll deadline.
  await evaluate(w, `() => {
    window.wheelScroll = null;
    window.addEventListener('wheel', event => {
      const started = performance.now();
      window.addEventListener('scroll', () => {
        window.wheelScroll = { delta: event.deltaY, elapsed: performance.now() - started, position: scrollY };
      }, { once: true });
    }, { once: true, passive: true });
    return true;
  }`);
  const { view } = await human(w, target, { kind: 'wheel', deltaX: 0, deltaY });
  const observed = await evaluate(w, `async () => {
    const deadline = performance.now() + 1000;
    while (!window.wheelScroll && performance.now() < deadline) await new Promise(resolve => setTimeout(resolve, 16));
    return { event: window.wheelScroll, position: scrollY };
  }`) as { event: { delta: number; elapsed: number; position: number } | null; position: number };
  assert.ok(observed.event, "No scroll observed after the wheel input");
  assert.equal(Math.sign(observed.event.delta), Math.sign(deltaY));
  assert.ok(observed.event.elapsed <= 1000, `Wheel took ${observed.event.elapsed}ms to scroll`);
  assert.equal(observed.position, observed.event.position);
  return { view, scrollY: observed.position };
}

test("packaged browser preserves page identity, input ownership and recovery", async () => {
  const a = worker('a'), b = worker('b');
  let av = view(await a.request({ kind: 'view' }));
  const bv = view(await b.request({ kind: 'view' }));
  assert.match(av.url, /\/a$/);
  assert.match(bv.url, /\/b$/);
  const frame = await a.frame();
  assert.equal(frame.pageId, av.pageId);
  assert.equal(frame.frame?.mimeType, 'image/jpeg');
  assert.deepEqual([...Buffer.from(frame.frame!.data, 'base64').subarray(0, 2)], [255, 216]);
  assert.deepEqual(frame.viewport, { width: 1440, height: 960 });

  const openerPageId = av.pageId;
  const beforePopupFrame = frame.frame!.sequence;
  const openButton = await evaluate(a, '() => { const r=document.querySelector("#open-popup").getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2} }') as { x: number; y: number };
  av = view(await a.request({ kind: 'view' }));
  assert.equal(await evaluate(a, '() => window.popupOpenCount ?? 0'), 0);
  av = (await human(a, av, { kind: 'mouseDown', ...openButton, button: 'left' })).view;
  av = (await human(a, av, { kind: 'mouseUp', ...openButton, button: 'left' })).view;
  av = view(await a.request({ kind: 'view' }));
  assert.equal(av.pageId, openerPageId);
  assert.equal(av.tabs.length, 2, JSON.stringify({ tabs: av.tabs, popupOpenCount: await evaluate(a, '() => window.popupOpenCount ?? 0') }));
  const popupTab = av.tabs.find(tab => tab.url.endsWith('/popup'));
  assert.ok(popupTab && !popupTab.selected);
  av = (await human(a, av, { kind: 'selectTab', id: popupTab.id })).view;
  const popupPageId = av.pageId;
  assert.notEqual(popupPageId, openerPageId);
  assert.match(av.url, /\/popup$/);
  assert.equal(await evaluate(a, '() => document.querySelector("h1").textContent'), 'Beta');
  const popupFrame = await a.frame(popupPageId, beforePopupFrame);
  assert.equal(popupFrame.pageId, popupPageId);
  const popupCapture = await a.request({ kind: 'capture', outputPath: join(root, 'popup-capture.png') });
  assert.ok(isRecord(popupCapture) && isRecord(popupCapture.targetObservation));
  assert.equal(popupCapture.targetObservation.pageId, popupPageId);
  const eventsBeforePopupClose = a.events.length;
  const closedPopupTarget = { pageId: popupPageId, viewRevision: av.viewRevision };
  await evaluate(a, '() => { setTimeout(() => window.close(), 1000); return true }');
  await vi.waitUntil(async () => {
    av = view(await a.request({ kind: 'view' }));
    return av.pageId === openerPageId && av.tabs.length === 1;
  }, { timeout: 4000, interval: 100 });
  assert.equal(av.pageId, openerPageId);
  assert.equal(av.tabs.length, 1);
  const popupCloseFailures = a.events.slice(eventsBeforePopupClose).filter(event => event.event === 'unavailable');
  assert.equal(popupCloseFailures.length, 0, JSON.stringify(popupCloseFailures));
  await assert.rejects(a.request({ kind: 'humanInput', target: closedPopupTarget, input: { kind: 'insertText', text: 'stale' } }), /changed/);
  assert.equal(await evaluate(a, '() => document.querySelector("h1").textContent'), 'Alpha');
  const resumedFrame = await a.frame(openerPageId, popupFrame.frame!.sequence);
  assert.equal(resumedFrame.pageId, openerPageId);
  const resumedCapture = await a.request({ kind: 'capture', outputPath: join(root, 'opener-capture.png') });
  assert.ok(isRecord(resumedCapture) && isRecord(resumedCapture.targetObservation));
  assert.equal(resumedCapture.targetObservation.pageId, openerPageId);
  await evaluate(a, '() => { document.querySelector("#open-popup").remove(); return true }');

  const button = await evaluate(a, '() => { const r=document.querySelector("#increment").getBoundingClientRect();return {x:r.x+r.width/2,y:r.y+r.height/2} }') as { x: number; y: number };
  av = view(await a.request({ kind: 'view' }));
  av = (await human(a, av, { kind: 'mouseMove', x: button.x, y: button.y })).view;
  av = (await human(a, av, { kind: 'mouseDown', x: button.x, y: button.y, button: 'left' })).view;
  av = (await human(a, av, { kind: 'mouseUp', x: button.x, y: button.y, button: 'left' })).view;
  assert.equal(await evaluate(a, '() => localStorage.count'), '1');
  assert.equal(await evaluate(b, '() => localStorage.count ?? "empty"'), 'empty');
  const selection = await evaluate(a, '() => { const node=document.querySelector("#selectable").firstChild;const range=document.createRange();range.setStart(node,0);range.setEnd(node,1);const first=range.getBoundingClientRect();range.setStart(node,16);range.setEnd(node,17);const last=range.getBoundingClientRect();return {start:{x:first.x+1,y:first.y+first.height/2},end:{x:last.right,y:last.y+last.height/2}} }') as { start: { x: number; y: number }; end: { x: number; y: number } };
  av = (await human(a, av, { kind: 'mouseDown', ...selection.start, button: 'left' })).view;
  av = (await human(a, av, { kind: 'mouseMove', ...selection.end })).view;
  av = (await human(a, av, { kind: 'mouseUp', ...selection.end, button: 'left' })).view;
  assert.match(await evaluate(a, '() => getSelection().toString()') as string, /Select these/);
  const down = await wheelAndRead(a, av, 1000);
  assert.ok(down.scrollY > 0);
  const up = await wheelAndRead(a, down.view, -1000);
  assert.equal(up.scrollY, 0);
  await call(a, 'browser_click', { target: '#message' });
  av = view(await a.request({ kind: 'view' }));
  av = (await human(a, av, { kind: 'insertText', text: '中文输入' })).view;
  assert.equal(await evaluate(a, '() => document.querySelector("#message").value'), '中文输入');

  await evaluate(a, '() => { const input=document.querySelector("#message");input.focus();input.select();return true }');
  av = view(await a.request({ kind: 'view' }));
  const copied = await human(a, av, { kind: 'copy' }); av = copied.view;
  assert.equal(copied.clipboardText, '中文输入');
  assert.equal(await evaluate(a, '() => window.copyCount'), 1);
  const cut = await human(a, av, { kind: 'cut' }); av = cut.view;
  assert.equal(cut.clipboardText, '中文输入');
  assert.equal(await evaluate(a, '() => window.cutCount'), 1);
  assert.equal(await evaluate(a, '() => document.querySelector("#message").value'), '');
  av = (await human(a, av, { kind: 'paste', text: '粘贴文本' })).view;
  assert.equal(await evaluate(a, '() => window.pasteCount'), 1);
  assert.equal(await evaluate(a, '() => document.querySelector("#message").value'), '粘贴文本');

  const initialKeyUps = await evaluate(a, '() => window.keyUpCount ?? 0') as number;
  const initialMouseUps = await evaluate(a, '() => window.mouseUpCount ?? 0') as number;
  av = (await human(a, av, { kind: 'keyDown', key: 'Shift' })).view;
  av = (await human(a, av, { kind: 'mouseDown', x: button.x, y: button.y, button: 'left' })).view;
  av = (await human(a, av, { kind: 'releaseInput' })).view;
  assert.equal(await evaluate(a, '() => window.keyUpCount'), initialKeyUps + 1);
  assert.equal(await evaluate(a, '() => window.mouseUpCount'), initialMouseUps + 1);
  av = (await human(a, av, { kind: 'keyDown', key: 'Shift' })).view;
  av = (await human(a, av, { kind: 'mouseDown', x: button.x, y: button.y, button: 'left' })).view;
  await a.request({ kind: 'observe', outputPath: join(root, 'agent-observe.png') });
  assert.equal(await evaluate(a, '() => window.keyUpCount'), initialKeyUps + 2);
  assert.equal(await evaluate(a, '() => window.mouseUpCount'), initialMouseUps + 2);
  await a.request({ kind: 'observe', outputPath: join(root, 'agent-observe-again.png') });
  assert.equal(await evaluate(a, '() => window.keyUpCount'), initialKeyUps + 2);
  assert.equal(await evaluate(a, '() => window.mouseUpCount'), initialMouseUps + 2);
  await evaluate(a, '() => { document.activeElement.blur(); return true }');
  await call(a, 'browser_press_key', { key: 'a' });
  assert.equal(await evaluate(a, '() => window.agentShift'), false);

  const originalPageId = av.pageId;
  await call(a, 'browser_tabs', { action: 'new', url: url('a') });
  av = view(await a.request({ kind: 'view' }));
  assert.equal(av.tabs.length, 2);
  assert.equal(av.tabs[0]?.url, av.tabs[1]?.url);
  assert.notEqual(av.pageId, originalPageId);
  const oldTarget = { pageId: originalPageId, viewRevision: av.viewRevision - 1 };
  await assert.rejects(a.request({ kind: 'humanInput', target: oldTarget, input: { kind: 'insertText', text: 'stale' } }), /changed/);
  const firstTab = av.tabs.find(tab => !tab.selected);
  assert.ok(firstTab);
  av = (await human(a, av, { kind: 'selectTab', id: firstTab.id })).view;
  assert.equal(av.pageId, originalPageId);
  assert.equal(await evaluate(a, '() => document.querySelector("#message").value'), '粘贴文本');

  const capture = await a.request({ kind: 'capture', outputPath: join(root, 'capture.png') });
  assert.ok(isRecord(capture) && isRecord(capture.targetObservation));
  assert.equal(capture.targetObservation.pageId, originalPageId);
  const capturePng = await readFile(join(root, 'capture.png'));
  assert.deepEqual([...capturePng.subarray(0, 8)], [137, 80, 78, 71, 13, 10, 26, 10]);
  assert.deepEqual([capturePng.readUInt32BE(16), capturePng.readUInt32BE(20)], [av.viewport.width, av.viewport.height]);
  await assert.rejects(call(a, 'browser_take_screenshot', { filename: '../outside.png' }), /plain file name/);
  await symlink(join(root, 'outside.png'), join(root, 'a', 'linked.png'));
  await assert.rejects(call(a, 'browser_take_screenshot', { filename: 'linked.png' }), /symbolic link/);
  await assert.rejects(readFile(join(root, 'outside.png')), { code: 'ENOENT' });
  await assert.rejects(call(a, 'browser_run_code_unsafe', { code: '() => 1' }), /Unsupported/);

  await call(a, 'browser_tabs', { action: 'close' });
  await call(a, 'browser_tabs', { action: 'close' });
  await assert.rejects(a.request({ kind: 'capture', outputPath: join(root, 'closed.png') }), /current Page|no open page/);
  await assert.rejects(call(a, 'browser_evaluate', { function: '() => 1' }), /no open page/);
  av = view(await a.request({ kind: 'view' }));
  assert.equal(av.tabs.length, 1);
  assert.match(av.url, /\/a$/);

  a.child.stdin.end(); await once(a.child, 'exit');
  assert.equal(await evaluate(b, '() => localStorage.count ?? "empty"'), 'empty');
  const a2 = worker('a');
  const fresh = view(await a2.request({ kind: 'view' }));
  assert.match(fresh.url, /\/a$/);
  assert.equal(await evaluate(a2, '() => localStorage.count ?? "empty"'), 'empty');
  const sameUrl = url('a') + '?same-nav';
  let navView = (await human(a2, fresh, { kind: 'navigate', url: sameUrl })).view;
  const beforeSameDocument = navView.viewRevision;
  navView = (await human(a2, navView, { kind: 'keyDown', key: 'Shift' })).view;
  // The key handler replaces the document. Observe the invalidation before
  // asking MCP to evaluate the replacement's current-page proof.
  if (navView.viewRevision <= beforeSameDocument) {
    navView = await a2.waitView(view => view.pageId === fresh.pageId && view.viewRevision > beforeSameDocument, 2000);
  }
  const confirmed = view(await a2.request({ kind: 'view' }));
  assert.equal(confirmed.pageId, fresh.pageId);
  assert.equal(confirmed.url, sameUrl);
  assert.ok(confirmed.viewRevision >= navView.viewRevision);
  assert.equal(navView.url, sameUrl);
  assert.ok(navView.viewRevision > beforeSameDocument, JSON.stringify({ beforeSameDocument, after: navView.viewRevision, sameNav: await evaluate(a2, '() => sessionStorage.sameNav') }));
  assert.equal(await evaluate(a2, '() => sessionStorage.sameNav'), '1');
  await call(a2, 'browser_press_key', { key: 'a' });
  assert.equal(await evaluate(a2, '() => window.agentShift'), false);
}, 120_000);
afterAll(async () => {
  for (const child of children) if (child.exitCode === null && child.signalCode === null) {
    const exited = once(child, 'exit');
    child.kill('SIGTERM');
    try {
      await vi.waitUntil(() => exited, { timeout: 2_000 });
    } catch {
      if (child.exitCode === null && child.signalCode === null) child.kill('SIGKILL');
      await vi.waitUntil(() => exited, { timeout: 3_000 });
    }
  }
  server.closeAllConnections();
  await server[Symbol.asyncDispose]();
  await rm(root, { recursive: true, force: true });
});
