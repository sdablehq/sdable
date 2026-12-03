import { build } from "esbuild";
import { readFileSync, mkdirSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { createServer } from "node:http";
import { chromium } from "@playwright/test";
import type { Browser } from "@playwright/test";
import { desktopRoot, repositoryRoot } from "../config/test-paths.ts";

const source = readFileSync(resolve(desktopRoot, "src/features/projects/ProjectLibrary.tsx"), "utf8");
const header = source.match(/<header className="project-library__header"[\s\S]*?<\/header>/)?.[0];
if (!header) throw new Error("Projects brand header was not found");
const output = resolve(repositoryRoot, ".runtime/readme-banner");
const bannerPath = resolve(repositoryRoot, "docs/assets/readme-banner.png");
mkdirSync(output, { recursive: true });
mkdirSync(resolve(repositoryRoot, "docs/assets"), { recursive: true });
await build({ stdin: { contents: `import React from 'react'; import {createRoot} from 'react-dom/client'; import {GrainGradient} from '@paper-design/shaders-react'; import {zhCN as t} from '../../i18n/locales/zh-CN.ts'; createRoot(document.getElementById('root')).render(${header});`, resolveDir: resolve(desktopRoot, "src/features/projects"), loader: "tsx" }, jsx: "automatic", bundle: true, format: "esm", outfile: `${output}/banner.js` });
const css = readFileSync(resolve(desktopRoot, "src/styles/_project-surfaces.scss"), "utf8").split('\n').filter(line => /^\.project-library__(header|title-background|brand)/.test(line)).join('\n');
writeFileSync(`${output}/index.html`, `<!doctype html><html><head><meta charset="utf-8"><style>:root{--color-accent:#0b817a;--color-accent-contrast:#fff;--font-size-display:34px}body{margin:0;font-family:system-ui,sans-serif}${css}.project-library__header{height:240px}.project-library__brand{transform:scale(1.8)}</style></head><body><div id="root"></div><script type="module" src="/banner.js"></script></body></html>`);
const server = createServer((req, res) => {
  const pathname = new URL(req.url!, 'http://localhost').pathname;
  const file = pathname === '/' ? `${output}/index.html` : pathname.startsWith('/assets/') ? resolve(desktopRoot, `public${pathname}`) : `${output}${pathname}`;
  try { res.setHeader('Content-Type', file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.svg') ? 'image/svg+xml' : 'text/html'); res.end(readFileSync(file)); } catch { res.writeHead(404); res.end(); }
});
await new Promise<void>(resolvePromise => server.listen(0, '127.0.0.1', resolvePromise));
let browser: Browser | undefined;
try {
  browser = await chromium.launch({headless:true, ...(process.env.SDABLE_BANNER_BROWSER_CHANNEL ? {channel:process.env.SDABLE_BANNER_BROWSER_CHANNEL} : {})});
  const page = await browser.newPage({viewport:{width:1000,height:240},deviceScaleFactor:2});
  page.on("pageerror", error => { throw error; });
  const address = server.address();
  if (!address || typeof address === 'string') throw new Error('Banner server has no TCP address');
  await page.goto(`http://127.0.0.1:${address.port}`);
  await page.locator('.project-library__title-background canvas').waitFor();
  await page.waitForTimeout(1500);
  const fits = await page.evaluate<boolean>(`(() => {
    const backgroundElement = document.querySelector('.project-library__title-background');
    const canvas = document.querySelector('.project-library__title-background canvas');
    if (!(backgroundElement instanceof HTMLElement) || !(canvas instanceof HTMLCanvasElement)) return false;
    const background = backgroundElement.getBoundingClientRect();
    const bounds = canvas.getBoundingClientRect();
    return canvas.width > 0 && canvas.height > 0 && Math.abs(bounds.width - background.width) < 1 && Math.abs(bounds.height - background.height) < 1;
  })()`);
  if (!fits) throw new Error('Projects shader canvas does not fill its background');
  await page.screenshot({path:bannerPath});
} finally { await browser?.close(); server.close(); }
console.log('Exported docs/assets/readme-banner.png from the Projects header');
