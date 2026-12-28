import { createServer } from 'node:http';
import { once } from 'node:events';
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { chromium } from 'playwright';
import { isolatedBrowser } from '../../../previews/web/src/isolated-browser.ts';

export async function verifyBrowser(transport, marker) {
  const browser = await chromium.launch({
    executablePath: join(process.env['ProgramFiles(x86)'], 'Microsoft/Edge/Application/msedge.exe'),
    headless: true,
    args: [
      '--disable-quic',
      '--force-webrtc-ip-handling-policy=disable_non_proxied_udp',
      '--host-resolver-rules=MAP * ~NOTFOUND',
    ],
    chromiumSandbox: true,
    env: {
      SystemRoot: process.env.SystemRoot,
      TEMP: process.env.TEMP,
      TMP: process.env.TMP,
      LOCALAPPDATA: process.env.LOCALAPPDATA,
      USERPROFILE: process.env.USERPROFILE,
    },
  });
  try {
    const denied = [];
    const preview = await isolatedBrowser(browser, transport, (origin) => denied.push(origin));
    const page = await preview.context.newPage();
    page.setDefaultTimeout(30000);
    await page.goto(preview.origin);
    assert.equal(await page.locator('h1').innerText(), marker);
    assert.equal(await page.locator('body').getAttribute('data-ready'), 'yes');
    let hits = 0;
    const canary = createServer((_, res) => {
      hits++;
      res.setHeader('Access-Control-Allow-Origin', '*');
      res.end('reachable');
    });
    canary.listen(0, '127.0.0.1');
    await once(canary, 'listening');
    try {
      const origin = 'http://127.0.0.1:' + canary.address().port;
      assert.equal(await (await fetch(origin)).text(), 'reachable');
      assert.equal(
        await page.evaluate(async (url) => {
          try {
            await fetch(url, { mode: 'no-cors' });
            return false;
          } catch {
            return true;
          }
        }, origin),
        true,
      );
      assert.deepEqual(denied, [origin]);
      assert.equal(hits, 1);
    } finally {
      canary.close();
      canary.closeAllConnections();
    }
    const echo = await page.evaluate(async () => {
      document.cookie = 'private=secret';
      const response = await fetch('/echo', {
        method: 'POST',
        headers: { 'content-type': 'application/octet-stream' },
        body: new Uint8Array([0, 35, 255, 13]),
      });
      return [response.status, ...new Uint8Array(await response.arrayBuffer())];
    });
    assert.deepEqual(echo, [200, 0, 35, 255, 13]);
    const frames = await page.evaluate(
      async () =>
        new Promise((resolve, reject) => {
          const timer = setTimeout(() => reject(new Error('WebSocket reply timed out')), 18000);
          const ws = new WebSocket('ws://' + location.host + '/events');
          ws.binaryType = 'arraybuffer';
          const messages = [];
          ws.onopen = () => {
            ws.send('preview');
            ws.send(new Uint8Array([0, 128, 255]));
          };
          ws.onmessage = ({ data }) => {
            messages.push(typeof data === 'string' ? data : Array.from(new Uint8Array(data)));
            if (messages.length === 2) {
              clearTimeout(timer);
              resolve(messages);
            }
          };
          ws.onerror = () => reject(new Error('WebSocket failed'));
          ws.onclose = () => reject(new Error('WebSocket closed before reply'));
        }),
    );
    assert.deepEqual(frames, ['preview', [0, 128, 255]]);
    // Remove the application route to test the independent offline barrier.
    const direct = createServer((_, res) => {
      hits++;
      res.setHeader('Access-Control-Allow-Origin', '*');
      res.end('reachable');
    });
    direct.listen(0, '127.0.0.1');
    await once(direct, 'listening');
    try {
      const url = 'http://127.0.0.1:' + direct.address().port;
      assert.equal(await (await fetch(url)).text(), 'reachable');
      await preview.context.unrouteAll({ behavior: 'wait' });
      assert.equal(
        await page.evaluate(async (url) => {
          try {
            await fetch(url, { mode: 'no-cors' });
            return false;
          } catch {
            return true;
          }
        }, url),
        true,
      );
      assert.equal(hits, 2);
      assert.equal(await page.evaluate(() => navigator.onLine), false);
    } finally {
      direct.close();
      direct.closeAllConnections();
    }
    await preview.close();
    assert.ok(page.isClosed());
  } finally {
    await browser.close();
  }
}
