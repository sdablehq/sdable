import { realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { errorDiagnostics, errorMessage } from '@sdable/node-operations/error-diagnostics';
import { ConfigurationRejection } from './configuration.ts';
import type { BundleRequest } from './request.ts';

export async function runBundleCli(entryUrl: string, execute: (request: BundleRequest) => Promise<unknown>): Promise<void> {
  if (!process.argv[1] || realpathSync(process.argv[1]) !== realpathSync(fileURLToPath(entryUrl))) return;
  let request: BundleRequest | undefined;
  try {
    const input: Buffer[] = [];
    for await (const chunk of process.stdin) input.push(chunk);
    request = JSON.parse(Buffer.concat(input).toString('utf8')) as BundleRequest;
    const result = await execute(request);
    process.stdout.write(JSON.stringify({ protocolVersion: 1, result }) + '\n');
  } catch (error) {
    if (request?.action === 'validate' && error instanceof ConfigurationRejection) {
      process.stdout.write(JSON.stringify({ protocolVersion: 1, rejection: { message: error.message,
        ...('data' in error ? { data: error.data } : {}) } }) + '\n');
      return;
    }
    process.stdout.write(JSON.stringify({ protocolVersion: 1, error: errorMessage(error), diagnostics: errorDiagnostics(error) }) + '\n');
    process.exitCode = 1;
  }
}
