import { test, expect } from 'vitest';
import { createServer } from 'node:net';
import { once } from 'node:events';
import { readWindowsStatus } from './windows-status.ts';
test('status is one-way and rejects legacy control, partial, and extra responses', async () => {
  let received = 0;
  const marker = 'SDABLE_PREVIEW_READY_V1\n';
  for (const text of [marker, 'HTTP/1.1 200 OK\r\n\r\n', '', marker + 'x', 'x'.repeat(128)]) {
    const server = createServer((socket) => {
      socket.on('data', (chunk) => {
        received += chunk.length;
      });
      socket.end(text);
    });
    server.listen(0, '127.0.0.1');
    await once(server, 'listening');
    try {
      const addr = server.address();
      if (!addr || typeof addr === 'string') throw new Error('No test listener');
      expect(await readWindowsStatus(addr.port)).toBe(text === marker);
    } finally {
      await new Promise<void>((resolve) => server.close(() => resolve()));
    }
  }
  expect(received).toBe(0);
});
