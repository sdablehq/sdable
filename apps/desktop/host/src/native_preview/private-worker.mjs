// Embedded by the Rust Host. This child never opens a reusable endpoint.
// Only the Host supplies paths and policy on the inherited channel.
import { createInterface } from 'node:readline';
import { pathToFileURL } from 'node:url';
import { isAbsolute } from 'node:path';
import { once } from 'node:events';

const lines = createInterface({input:process.stdin, crlfDelay:Infinity});
const send = async result => {
  if (!process.stdout.write(JSON.stringify({protocolVersion:1,result})+'\n')) await once(process.stdout,'drain');
};
let driver;
let closed = false;
process.stdin.once('end',()=>{ closed = true; });
try {
  for await (const line of lines) {
    const request=JSON.parse(line);
    if (closed) break;
    if (!driver) {
      const {sdk, binaryPath, policy, nonce}=request;
      if (request.action !== 'connectPrivate' || ![sdk,binaryPath,policy].every(p=>typeof p==='string' && isAbsolute(p))
          || typeof nonce !== 'string' || !nonce) throw new Error('Missing Host capability');
      const {CuaDriver,SessionPermissionMode}=await import(pathToFileURL(sdk).href);
      const mode=SessionPermissionMode.Bounded;
      driver=CuaDriver.createPrivateWorker({
        binaryPath, hostBundleId:'com.sdable.desktop', inheritStderr:true,
        configuredDriver:{claudeCodeCompatibility:false,authorization:{
          allowedModes:[mode], compatibilityMode:mode, compatibilityCapabilityManifestPath:policy,
          unrestrictedAcknowledged:false, maxSessionTtlSeconds:120n, maxIdleTtlSeconds:60n,
        }},
        environment:[{name:'CUA_DRIVER_RS_TELEMETRY_ENABLED',value:'false'}],
      });
      const meta=await driver.metadata({signal:AbortSignal.timeout(8000)});
      if (!meta.embedded || meta.driverVersion !== '0.28.2') throw new Error('Unsupported private driver');
      await send({nonce,workerPid:process.pid,driverPid:meta.pid});
      continue;
    }
    if (request.action!=='call' || !['get_window_state','set_value'].includes(request.name)) {
      throw new Error('Invalid private operation');
    }
    const result=await driver.callTool(request.name,JSON.stringify(request.args),{signal:AbortSignal.timeout(12000)});
    const envelope=JSON.parse(result.rawJson);
    if (!Array.isArray(envelope.content) || Boolean(envelope.isError)!==result.isError) throw new Error('Invalid private result');
    if (result.isError) envelope.driverErrorCode = result.errorCode;
    await send(envelope);
  }
} finally {
  lines.close();
  process.stdin.destroy();
  if (driver) {
    try { await driver.shutdown(); }
    finally { driver.uniffiDestroy?.(); }
  }
}
