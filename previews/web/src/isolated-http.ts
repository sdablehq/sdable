import { randomBytes, timingSafeEqual } from 'node:crypto';
import { createServer, request, type IncomingMessage, type ServerResponse } from 'node:http';
import { Duplex } from 'node:stream';

// One capability per relay generation. Deliver through the registered Host IPC
// channel only. Neither browser cookies nor project credentials travel upstream.
export function isolatedHttp(exchange: (input: Buffer) => Promise<Buffer>) {
  const token = randomBytes(32).toString('hex');
  const secret = Buffer.from('Bearer ' + token);
  let active = false;
  let closed = false;
  const server = createServer({ maxHeaderSize: 16384, requestTimeout: 15000, headersTimeout: 5000 });
  server.maxConnections = 16;
  server.maxRequestsPerSocket = 1;
  server.setTimeout(20000, socket => socket.destroy());
  server.on('request', (req, res) => {
    res.setHeader('connection','close');
    res.setHeader('cache-control','no-store');
    const address = server.address();
    const host = address && typeof address === 'object' ? '127.0.0.1:' + address.port : '';
    const sent = Buffer.from(req.headers.authorization ?? '');
    if (closed || !host || req.headers.host !== host || req.headersDistinct.host?.length !== 1
      || req.headersDistinct.authorization?.length !== 1 || sent.length !== secret.length || !timingSafeEqual(secret, sent)
      || (req.headers.origin !== undefined && req.headers.origin !== 'http://' + host)
      || (req.headers['sec-fetch-site'] !== undefined && !['none','same-origin'].includes(req.headers['sec-fetch-site']))
      || !['GET','HEAD','POST'].includes(req.method ?? '') || !/^\/(?!\/)[!-~]*$/.test(req.url ?? '')
      || /[\\#]/.test(req.url ?? '') || req.headers.upgrade || req.headers['transfer-encoding']) {
      res.writeHead(403).end();
      return;
    }
    if (active) { res.writeHead(429).end(); return; }
    active = true;
    void forward(req, res, exchange).catch(() => {
      if (!res.headersSent) res.writeHead(503).end();
      else res.destroy();
    }).finally(() => { active = false; });
  });
  server.on('checkContinue', (_,res) => res.writeHead(417).end());
  server.on('connect', (_,socket) => socket.destroy());
  server.on('upgrade', (_,socket) => socket.destroy());
  return {
    token, server,
    close() {
      closed = true;
      server.close();
      server.closeAllConnections();
    },
  };
}

async function forward(req: IncomingMessage, res: ServerResponse, exchange: (input: Buffer) => Promise<Buffer>) {
  const size = Number(req.headers['content-length'] ?? 0);
  if (!Number.isSafeInteger(size) || size < 0 || size > 96 * 1024 || (req.method !== 'POST' && size)) {
    res.writeHead(413).end();
    return;
  }
  const body: Buffer[] = [];
  for await (const chunk of req) body.push(chunk);
  if (!req.complete || res.destroyed || Buffer.concat(body).length !== size) throw new Error('Incomplete HTTP request');

  // Let Node serialize and parse HTTP. The transport has no TCP fallback.
  const output: Buffer[] = [];
  const socket = new Duplex({
    read() {},
    write(chunk, _encoding, done) { output.push(Buffer.from(chunk)); done(); },
  });
  const headers: Record<string,string> = { host:'localhost:8080', connection:'close' };
  if (req.method === 'POST') headers['content-length'] = String(size);
  for (const key of ['accept','content-type','range']) {
    const value = req.headers[key];
    if (typeof value === 'string') headers[key] = value;
  }
  await new Promise<void>((resolve,reject) => {
    const client = request({
      method:req.method, path:req.url, headers, createConnection: () => socket,
      maxHeaderSize: 16384, signal: AbortSignal.timeout(18000),
    }, response => {
      const data: Buffer[] = [];
      response.on('error',reject);
      response.on('data',chunk => data.push(chunk));
      response.on('end', () => {
        const status = response.statusCode ?? 0;
        if (!response.complete || status < 200 || status > 599 || res.destroyed) {
          reject(new Error('Invalid isolated response'));
          return;
        }
        for (const key of ['content-type','content-encoding','content-range','accept-ranges']) {
          const value = response.headers[key];
          if (typeof value === 'string') res.setHeader(key,value);
        }
        res.writeHead(status).end(Buffer.concat(data));
        resolve();
      });
    });
    client.once('error',reject);
    client.once('upgrade', (_,upgraded) => { upgraded.destroy(); reject(new Error('Unexpected HTTP upgrade')); });
    client.once('finish', () => {
      void exchange(Buffer.concat(output)).then(reply => {
        if (!Buffer.isBuffer(reply) || reply.length > 8 * 1024 * 1024) throw new Error('Invalid HTTP response size');
        socket.push(reply);
        socket.push(null);
      }).catch(error => client.destroy(error));
    });
    client.end(Buffer.concat(body));
  }).finally(() => socket.destroy());
}
