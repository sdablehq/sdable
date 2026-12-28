import {createInterface} from 'node:readline';
import {execute} from './service-entry.ts';
import {workerResponse} from './worker-protocol.ts';
import {withCua} from './cua-sdk.ts';
import {errorDiagnostics, errorMessage} from '@sdable/node-operations/error-diagnostics';
import type {BundleRequest} from '@sdable/service-runtime/dispatcher';

let input: ReturnType<typeof createInterface> | undefined;
try {
  // Older macOS Hosts pass only the socket. Windows has no legacy worker.
  const pid = process.argv[3] === undefined && process.platform === 'darwin' ? undefined : Number(process.argv[3]);
  if (pid !== undefined && (!Number.isSafeInteger(pid) || pid <= 0)) throw new Error('Missing native driver identity');
  await withCua(process.argv[2], async call => {
    input = createInterface({input:process.stdin, crlfDelay:Infinity});
    for await (const line of input) {
      const request = JSON.parse(line) as BundleRequest;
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
