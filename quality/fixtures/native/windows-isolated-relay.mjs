// One short-lived loopback listener per binding. No engine access here.
import { createServer } from 'node:http';

if (process.env.SDABLE_TEST_RESOURCE_CONTEXT || process.env.SDABLE_TEST_WSL_DOCKER_ROOT) {
  throw new Error('A relay must not inherit the Host ticket or engine configuration');
}
let busy = false;
const server = createServer((req,res) => {
  if (busy || req.method !== 'GET' || req.url !== '/' || req.headers.host !== '127.0.0.1:'+server.address().port) {
    res.writeHead(403).end();
    return;
  }
  busy = true;
  process.once('message', body => {
    busy = false;
    if (typeof body === 'string' && /^[a-f0-9-]{36}$/.test(body)) {
      res.writeHead(200,{'Content-Type':'text/plain','Connection':'close'}).end(body);
    } else res.writeHead(503,{'Connection':'close'}).end();
  });
  process.send('probe');
});
server.listen(Number(process.argv[2]),'127.0.0.1',()=>process.send(server.address().port));
process.on('disconnect',()=>{
  server.close();
  server.closeAllConnections();
});
