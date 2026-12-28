// Copied into the read-only test project alongside a lockfile-pinned local
// dependency. No Windows, Host, or container-engine interface is available.
import { createServer } from 'node:http';
import { readFileSync, writeFileSync } from 'node:fs';
import { WebSocketServer } from 'ws';
const marker = readFileSync('/project/input', 'utf8');
const server = createServer((req, res) => {
  if (req.headers.authorization || req.headers.cookie) return res.writeHead(403).end();
  if (req.method === 'GET' && req.url === '/') {
    res.setHeader('content-type', 'text/html; charset=utf-8');
    res.end(
      '<!doctype html><title>Isolated app</title><h1>' + marker + '</h1><script src="/app.js"></script>',
    );
  } else if (req.method === 'GET' && req.url === '/app.js') {
    res.setHeader('content-type', 'application/javascript');
    res.end('document.body.dataset.ready="yes"');
  } else if (
    req.method === 'POST' &&
    req.url === '/echo' &&
    req.headers['content-type'] === 'application/octet-stream'
  ) {
    res.setHeader('content-type', 'application/octet-stream');
    req.pipe(res);
  } else res.writeHead(404).end();
});
const sockets = new WebSocketServer({ server, path: '/events', maxPayload: 65536 });
sockets.on('connection', (socket, request) => {
  if (request.headers.authorization || request.headers.cookie) return socket.close();
  socket.on('message', (data, binary) => socket.send(data, { binary }));
});
server.listen(8080, '127.0.0.1', () => writeFileSync('/data/ready', marker));
// Stopping must work even if project code ignores TERM.
process.on('SIGTERM', () => {});
