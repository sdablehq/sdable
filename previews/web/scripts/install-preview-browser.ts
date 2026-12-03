import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { productRoot } from './composition.ts';

export function installPreviewBrowser(): void {
  const require = createRequire(join(productRoot, 'package.json'));
  const mcpRequire = createRequire(require.resolve('@playwright/mcp'));
  const cores = new Set([dirname(require.resolve('playwright-core/package.json')), dirname(mcpRequire.resolve('playwright-core/package.json'))]);
  for (const core of cores) {
    const result = spawnSync(process.execPath, [join(core, 'cli.js'), 'install', '--only-shell', 'chromium'], {
      cwd: productRoot, stdio: 'inherit', env: { ...process.env, PLAYWRIGHT_BROWSERS_PATH: '0' },
    });
    if (result.error || result.status !== 0) throw new Error(result.error?.message ?? `Browser install failed: ${result.status}`);
  }
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) installPreviewBrowser();
