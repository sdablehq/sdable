import { randomUUID } from 'node:crypto';
import type { ChildProcessWithoutNullStreams } from 'node:child_process';
import { Duplex } from 'node:stream';
import type { Browser, WebSocketRoute } from 'playwright-core';
import WebSocket from 'ws';

interface Exchange {
  status: number;
  headers: Record<string, string | string[] | undefined>;
  body: Buffer;
}
interface IsolatedTransport {
  request(path: string, body?: Buffer, contentType?: string): Promise<Exchange>;
  open(): ChildProcessWithoutNullStreams;
  verify(): void;
}

// Use a dedicated context and an unresolvable per-run origin. Routes own the
// only credentials. Do not install this on a shared profile or existing tab.
export async function isolatedBrowser(
  browser: Browser,
  transport: IsolatedTransport,
  onDenied?: (origin: string) => void,
) {
  const context = await browser.newContext({ serviceWorkers: 'block', acceptDownloads: false, offline: true });
  const host = 'preview-' + randomUUID() + '.invalid';
  const origin = 'http://' + host;
  let closed = false;
  const bridges = new Set<() => void>();
  // Keep closing WSL clients in the limit until Windows confirms their exit.
  const clients = new Set<Promise<void>>();
  async function drain() {
    let timeout: NodeJS.Timeout | undefined;
    try {
      await Promise.race([
        Promise.all(clients),
        new Promise<never>((_, reject) => {
          timeout = setTimeout(() => reject(new Error('Isolated streams did not exit')), 5000);
        }),
      ]);
    } finally {
      clearTimeout(timeout);
    }
  }
  function stop() {
    closed = true;
    for (const close of bridges) close();
  }
  context.once('close', stop);
  // The relay accepts one request at a time. Bound the wait queue and never
  // retry a POST, even after a transport failure.
  let queue = Promise.resolve();
  let outstanding = 0;
  try {
    await context.route('**/*', async (route) => {
      const request = route.request();
      const url = new URL(request.url());
      const body = request.postDataBuffer();
      if (
        closed ||
        url.origin !== origin ||
        url.username ||
        url.password ||
        outstanding >= 16 ||
        !['GET', 'POST'].includes(request.method()) ||
        (body?.length ?? 0) > 96 * 1024
      ) {
        onDenied?.(url.origin);
        await route.abort('blockedbyclient');
        return;
      }
      outstanding++;
      const pending = queue.then(async () => {
        if (closed) throw new Error('Isolated browser closed');
        const data = request.method() === 'POST' ? (body ?? Buffer.alloc(0)) : undefined;
        return transport.request(url.pathname + url.search, data, request.headers()['content-type']);
      });
      queue = pending.then(
        () => {},
        () => {},
      );
      try {
        const result = await pending;
        if (closed) throw new Error('Isolated browser closed');
        const headers: Record<string, string> = { 'cache-control': 'no-store' };
        for (const name of ['content-type', 'content-encoding']) {
          const value = result.headers[name];
          if (typeof value === 'string') headers[name] = value;
        }
        await route.fulfill({ status: result.status, headers, body: result.body });
      } catch {
        await route.abort('failed').catch(() => {});
      } finally {
        outstanding--;
      }
    });
    await context.routeWebSocket('**/*', async (route) => {
      const url = new URL(route.url());
      if (closed || url.origin !== 'ws://' + host || url.username || url.password || clients.size >= 4) {
        await route.close({ code: 1008 });
        return;
      }
      try {
        const upstream = transport.open();
        const finished = new Promise<void>((resolve) => upstream.once('close', () => resolve()));
        clients.add(finished);
        void finished.then(() => clients.delete(finished));
        const release = bridgeSocket(route, url, upstream, transport.verify, (close) =>
          bridges.delete(close),
        );
        if (release) bridges.add(release);
      } catch {
        await route.close({ code: 1011 });
      }
    });
    return {
      context,
      origin,
      async close() {
        stop();
        await Promise.all([context.close(), drain()]);
      },
    };
  } catch (error) {
    stop();
    await context.close();
    throw error;
  }
}

function bridgeSocket(
  route: WebSocketRoute,
  url: URL,
  child: ChildProcessWithoutNullStreams,
  verify: () => void,
  ended: (release: () => void) => void,
) {
  const wire = Duplex.from({ readable: child.stdout, writable: child.stdin });
  child.stderr.resume();
  let socket: WebSocket | undefined;
  let done = false;
  let idle: NodeJS.Timeout;
  const close = () => {
    if (done) return;
    done = true;
    clearTimeout(idle);
    socket?.terminate();
    wire.destroy();
    if (child.exitCode === null) child.kill();
    void route.close().catch(() => {});
    ended(close);
  };
  const touch = () => {
    clearTimeout(idle);
    idle = setTimeout(close, 30000);
  };
  child.once('error', close);
  child.once('exit', close);
  wire.on('error', close);
  try {
    // The stream is the validated, namespace-pinned docker exec connection.
    // No URL supplied by the page can select a network destination.
    const ws = new WebSocket('ws://localhost:8080' + url.pathname + url.search, {
      createConnection: () => wire,
      handshakeTimeout: 10000,
      maxPayload: 1024 * 1024,
      perMessageDeflate: false,
      followRedirects: false,
    });
    socket = ws;
    ws.on('error', close);
    ws.once('close', close);
    route.onClose(close);
    const pending: (string | Buffer)[] = [];
    let bytes = 0;
    route.onMessage((message) => {
      if (done) return;
      touch();
      if (Buffer.byteLength(message) + bytes + ws.bufferedAmount > 1024 * 1024) return close();
      if (ws.readyState === WebSocket.OPEN) ws.send(message);
      else if (ws.readyState === WebSocket.CONNECTING && pending.length < 32) {
        bytes += Buffer.byteLength(message);
        pending.push(message);
      } else close();
    });
    ws.once('open', () => {
      try {
        verify();
        for (const message of pending) ws.send(message);
        pending.length = 0;
        bytes = 0;
      } catch {
        close();
      }
    });
    ws.on('message', (data, binary) => {
      if (done) return;
      touch();
      if (!Buffer.isBuffer(data)) return close();
      route.send(binary ? data : data.toString());
    });
    touch();
  } catch {
    close();
  }
  return done ? undefined : close;
}
