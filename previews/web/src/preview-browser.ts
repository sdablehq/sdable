import { createInterface } from 'node:readline';
import { mkdir } from 'node:fs/promises';
import { browserConnection, excludedTools, isTransportError, PreviewBrowserOwner } from './preview-browser/owner.ts';
import type { PreviewBrowserInput, PreviewBrowserTarget } from '@sdable/preview-contracts/browser-protocol';
import { errorDiagnostics, errorMessage } from '@sdable/node-operations/error-diagnostics';

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}
function response(value: unknown): void { process.stdout.write(JSON.stringify({ protocolVersion: 1, ...(value as Record<string, unknown>) }) + '\n'); }

if (process.argv[2] === '--catalog') {
  const connection = await browserConnection();
  try { console.log(JSON.stringify((await connection.client.listTools()).tools.filter(tool => !excludedTools.has(tool.name)))); }
  finally { await connection.close(); }
} else if (process.argv[2]) {
  const [endpoint, outputDir, executablePath] = process.argv.slice(2);
  if (!endpoint || !outputDir) throw new Error('Preview browser requires endpoint and output directory');
  await mkdir(outputDir, { recursive: true });
  const owner = await PreviewBrowserOwner.start(endpoint, outputDir, executablePath, response);
  try {
    for await (const line of createInterface({ input: process.stdin, terminal: false })) {
      try {
        const request: unknown = JSON.parse(line);
        if (!isRecord(request)) throw new Error('Invalid Preview browser request');
        const result = await owner.enqueue(async () => {
          switch (request.kind) {
            case 'view': return owner.view();
            case 'observe': return owner.observe(request.outputPath as string);
            case 'capture': return owner.capture(request.outputPath as string);
            case 'tool':
              if (typeof request.name !== 'string') throw new Error('Invalid Preview browser tool name');
              return owner.tool(request.name, request.arguments);
            case 'humanInput':
              if (!isRecord(request.target) || !isRecord(request.input)) throw new Error('Invalid Preview browser input');
              return owner.humanInput(request.target as unknown as PreviewBrowserTarget, request.input as PreviewBrowserInput);
            default: throw new Error('Unsupported Preview browser request');
          }
        });
        response({ result });
      } catch (error) {
        response({ error: errorMessage(error), diagnostics: errorDiagnostics(error), fatal: isTransportError(error) });
        if (isTransportError(error)) break;
      }
    }
  } finally { await owner.close(); }
}
