import assert from 'node:assert/strict';
import { once } from 'node:events';
import { test } from 'vitest';
import { isolatedHttp } from './isolated-http.ts';

test('relay requires its own capability and filters HTTP in both directions', async () => {
  const calls: Buffer[] = [];
  const relay = isolatedHttp(async input => {
    calls.push(input);
    return Buffer.from('HTTP/1.1 201 Created\r\nContent-Type: text/plain\r\nSet-Cookie: secret=x\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n');
  });
  relay.server.listen(0,'127.0.0.1');
  await once(relay.server,'listening');
  try {
    const address=relay.server.address();
    assert.ok(address && typeof address !== 'string');
    const url='http://127.0.0.1:'+address.port;
    const authorization='Bearer '+relay.token;
    for (const headers of [{},{authorization:'Bearer invalid'},{authorization,origin:'https://example.org'}]) {
      assert.equal((await fetch(url,{headers})).status,403);
    }
    assert.equal((await fetch(url+'//invalid',{headers:{authorization}})).status,403);
    assert.equal(calls.length,0);
    const response=await fetch(url+'/a/b?q=a%20b',{method:'POST',body:'input',headers:{authorization,origin:url,cookie:'secret=abc'}});
    assert.equal(response.status,201);
    assert.equal(await response.text(),'ok');
    assert.equal(response.headers.get('set-cookie'),null);
    const raw=calls[0]!.toString();
    assert.match(raw,/^POST \/a\/b\?q=a%20b HTTP\/1\.1\r\n/);
    assert.ok(raw.endsWith('\r\n\r\ninput'));
    assert.doesNotMatch(raw,/authorization|cookie|secret|origin/i);
  } finally { relay.close(); }
});

test('relay closes incomplete and failed upstream requests without returning partial data',async()=>{
  let failed=false;
  const relay=isolatedHttp(async()=>{
    if (failed) throw new Error('engine mismatch');
    failed=true;
    return Buffer.from('HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\ntruncated');
  });
  relay.server.listen(0,'127.0.0.1');
  await once(relay.server,'listening');
  try {
    const address=relay.server.address();
    assert.ok(address && typeof address !== 'string');
    for(let i=0;i<2;i++) {
      const response: Response = await fetch('http://127.0.0.1:'+address.port,{headers:{authorization:'Bearer '+relay.token}});
      assert.equal(response.status,503);
      assert.equal(await response.text(),'');
    }
  } finally { relay.close(); }
});
