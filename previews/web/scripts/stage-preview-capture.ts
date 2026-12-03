import { cp, mkdir, rm } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import { build } from 'esbuild';
import { productRoot, stageRoot } from './composition.ts';

export async function stagePreviewCapture(destination = join(stageRoot, 'capture')): Promise<void> {
  const require = createRequire(join(productRoot, 'package.json'));
  const core = dirname(require.resolve('playwright-core/package.json'));
  await rm(destination, { recursive: true, force: true }); await mkdir(destination, { recursive: true });
  await cp(core, join(destination, 'playwright-core'), { recursive: true, dereference: true });
  const mcpRoot = dirname(require.resolve('@playwright/mcp/package.json'));
  const mcpRequire = createRequire(join(mcpRoot, 'index.js'));
  const mcpDestination = join(destination, 'node_modules/@playwright/mcp');
  await cp(mcpRoot, mcpDestination, { recursive: true, dereference: true });
  for (const name of ['playwright', 'playwright-core']) {
    await cp(dirname(mcpRequire.resolve(`${name}/package.json`)), join(mcpDestination, 'node_modules', name), { recursive: true, dereference: true });
  }
  for (const [source, target] of [['preview-record', 'record'], ['preview-fixtures', 'preview-fixtures'], ['serve-static', 'serve-static'], ['preview-browser', 'browser']]) {
    await build({ entryPoints: [join(productRoot, 'src', source + '.ts')], outfile: join(destination, target + '.mjs'),
      bundle: true, platform: 'node', format: 'esm', target: 'node22', external: ['@playwright/mcp', 'playwright-core'],
    });
  }
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await stagePreviewCapture();
