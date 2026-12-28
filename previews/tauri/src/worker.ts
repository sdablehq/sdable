import { privateControl, supportsForeground } from './platform.ts';
import {createInterface} from 'node:readline';
import {execute} from './service-entry.ts';
import {workerResponse} from './worker-protocol.ts';
import {withCua} from './cua-sdk.ts';
import {errorDiagnostics, errorMessage} from '@sdable/node-operations/error-diagnostics';
import type {BundleRequest} from '@sdable/service-runtime/dispatcher';

let input: ReturnType<typeof createInterface> | undefined;
try {
  input = createInterface({input:process.stdin, crlfDelay:Infinity});
  const lines = input[Symbol.asyncIterator]();
  let socket = process.argv[2];
  let pid = process.argv[3] === undefined ? undefined : Number(process.argv[3]);
  let nonce: string | undefined;
  if (privateControl) {
    if (process.argv.length !== 2) throw new Error('Windows native connection requires an inherited Host channel');
    const frame = await lines.next();
    if (frame.done) throw new Error('Missing native Host handshake');
    const hello = JSON.parse(frame.value);
    if (hello.protocolVersion !== 1 || hello.action !== 'connect' || typeof hello.nonce !== 'string' ||
        !hello.nonce || !Number.isSafeInteger(hello.driverPid)) throw new Error('Invalid native Host handshake');
    socket = hello.socket;
    pid = hello.driverPid;
    nonce = hello.nonce;
  }
  // Older macOS Hosts pass only the socket.
  if (pid === undefined ? !supportsForeground : !Number.isSafeInteger(pid) || pid <= 0) {
    throw new Error('Missing native driver identity');
  }
  await withCua(socket, async call => {
    if (nonce) process.stdout.write(JSON.stringify({protocolVersion:1,result:{nonce,driverPid:pid,workerPid:process.pid}})+'\n');
    for (;;) {
      const frame = await lines.next();
      if (frame.done) break;
      const request = JSON.parse(frame.value) as BundleRequest;
      if (!['computer','capture','nativeTool'].includes(request.action) || request.bundleId !== 'tauri') throw new Error('Invalid native control operation');
      process.stdout.write(JSON.stringify(await workerResponse(() => execute(request,call)))+'\n');
    }
  }, pid);
} catch(error) {
  process.stdout.write(JSON.stringify({protocolVersion:1,error:errorMessage(error),diagnostics:errorDiagnostics(error),fatal:true})+'\n');
  process.exitCode=1;
} finally {
  input?.close();
  process.stdin.destroy();
}
