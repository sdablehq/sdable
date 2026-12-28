import { randomUUID } from 'node:crypto';
import type { ChildProcess } from 'node:child_process';
import { once } from 'node:events';
import { connect } from 'node:net';
import { request, type IncomingHttpHeaders } from 'node:http';
import {
  bindRelay,
  type IsolationReceipt,
  type RelayIdentity,
  type isolatedInstance,
} from './isolated-instance.ts';

type Sample = (port: number) => Promise<RelayIdentity>;
interface Relay {
  port: number;
  token: string;
  child: ChildProcess;
  check: ReturnType<typeof bindRelay>;
  receipt: IsolationReceipt;
  sample: Sample;
}

// The trusted owner alone can use the engine. A loopback relay child knows
// neither the instance ID nor the resource ticket.
export async function registerRelay(
  child: ChildProcess,
  instance: ReturnType<typeof isolatedInstance>,
  receipt: IsolationReceipt,
  sample: Sample,
): Promise<Relay> {
  const [ready] = await once(child, 'message', { signal: AbortSignal.timeout(5000) });
  if (
    !child.pid ||
    !Number.isInteger(ready?.port) ||
    ready.port <= 0 ||
    ready.port > 65535 ||
    typeof ready.token !== 'string' ||
    !/^[0-9a-f]{64}$/.test(ready.token)
  )
    throw new Error('Invalid relay handshake');
  const { port, token } = ready;
  const check = bindRelay(receipt, await sample(port), child.pid);
  let active = false;
  child.on('message', async (message) => {
    if (typeof message === 'object' && message !== null && 'checked' in message) return;
    if (
      typeof message !== 'object' ||
      message === null ||
      !('id' in message) ||
      !('input' in message) ||
      !Number.isSafeInteger(message.id) ||
      !Buffer.isBuffer(message.input) ||
      active
    ) {
      if (child.connected) child.disconnect();
      return;
    }
    active = true;
    let body: Buffer | null = null;
    try {
      check(await sample(port), receipt);
      const data = instance.exchange(message.input);
      check(await sample(port), receipt);
      body = data;
    } catch {
      // Never forward stale bytes, the engine command line or its stderr.
    } finally {
      active = false;
      if (child.connected)
        child.send({ id: message.id, body }, (error) => {
          if (error && child.connected) child.disconnect();
        });
    }
  });
  return { port, token, child, check, receipt, sample };
}

interface Result {
  status: number;
  headers: IncomingHttpHeaders;
  body: Buffer;
}

// Authenticate the connected socket before sending a credential or any
// application data. The child records the accepted loopback four-tuple.
// A replacement process listening on the same port cannot answer on its IPC.
export async function relayRequest(
  { port, check, receipt, child, token, sample }: Relay,
  path = '/',
  body?: Buffer,
  contentType = 'application/octet-stream',
): Promise<Result> {
  const socket = connect(port, '127.0.0.1');
  const signal = AbortSignal.timeout(20000);
  socket.on('error', () => socket.destroy());
  try {
    await once(socket, 'connect', { signal });
    check(await sample(port), receipt);
    if (!child.connected || socket.destroyed) throw new Error('Disconnected isolated relay');
    const challenge = randomUUID();
    const confirmation = once(child, 'message', { signal });
    child.send({ check: challenge, port: socket.localPort }, (error) => {
      if (error) socket.destroy();
    });
    const [answer] = await confirmation;
    if (answer?.checked !== challenge || answer.owned !== true || socket.destroyed || !child.connected) {
      throw new Error('Unconfirmed relay connection');
    }
    const result = await new Promise<Result>((resolve, reject) => {
      const headers = { authorization: 'Bearer ' + token };
      if (body)
        Object.assign(headers, {
          'content-length': body.length,
          'content-type': contentType,
          origin: 'http://127.0.0.1:' + port,
        });
      const req = request(
        {
          hostname: '127.0.0.1',
          port,
          path,
          headers,
          method: body ? 'POST' : 'GET',
          signal,
          createConnection: () => socket,
        },
        (res) => {
          const parts: Buffer[] = [];
          let size = 0;
          res.on('error', reject);
          res.on('data', (chunk: Buffer) => {
            size += chunk.length;
            if (size > 8 * 1024 * 1024) res.destroy(new Error('Oversized relay response'));
            else parts.push(chunk);
          });
          res.on('end', () => {
            if (!res.complete || !res.statusCode) reject(new Error('Incomplete relay response'));
            else resolve({ status: res.statusCode, headers: res.headers, body: Buffer.concat(parts) });
          });
        },
      );
      req.on('error', reject);
      req.end(body);
    });
    check(await sample(port), receipt);
    return result;
  } finally {
    socket.destroy();
  }
}
