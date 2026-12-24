import { pathToFileURL } from "node:url";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { readFile } from "node:fs/promises";
import {
  buildIpcStubSource,
  digestFixtureSet,
  matchHttpFixture,
  validateFixtureSet,
  type FixtureSet,
} from "./preview-fixtures.ts";

const argv = process.argv.slice(2);
let endpoint: string | undefined;
let route: string | undefined;
let output: string | undefined;
let fixturesPath: string | undefined;
let boundary: string | undefined;
let viewport: string | undefined;
let deviceScaleFactor = 1;
let clock: string | undefined;
for (let index = 0; index < argv.length; index += 1) {
  const value = argv[index];
  if (value === "--fixtures") fixturesPath = argv[++index];
  else if (value === "--boundary") boundary = argv[++index];
  else if (value === "--viewport") viewport = argv[++index];
  else if (value === "--device-scale-factor") {
    deviceScaleFactor = Number(argv[++index]);
    if (!Number.isFinite(deviceScaleFactor) || deviceScaleFactor < 1 || deviceScaleFactor > 3) {
      throw new Error("Invalid device scale factor");
    }
  }
  else if (value === "--clock") clock = argv[++index];
  else if (!endpoint) endpoint = value;
  else if (!route) route = value;
  else if (!output) output = value;
}
if (!endpoint || !route?.startsWith("/") || !output) throw new Error("usage: preview-capture <endpoint> </route> <output.png>");
let fixtures: FixtureSet | null = null;
if (fixturesPath) {
  const value: unknown = JSON.parse(await readFile(fixturesPath, "utf8"));
  const check = validateFixtureSet(value);
  if (!check.ok) throw new Error(check.error);
  fixtures = value as FixtureSet;
  if (boundary && fixtures.boundary !== boundary) {
    throw new Error(`fixture boundary ${fixtures.boundary} does not match ${boundary}`);
  }
}
const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const corePath = process.env.SDABLE_PLAYWRIGHT_CORE || join(scriptDirectory, "..", "node_modules", "playwright-core", "index.mjs");
const { chromium } = await import(pathToFileURL(corePath).href) as typeof import("playwright-core");
const browser = await chromium.launch({ headless: true });
try {
  const parsedViewport = viewport ? parseViewport(viewport) : { width: 1440, height: 960 };
  const context = await browser.newContext({ viewport: parsedViewport, deviceScaleFactor });
  if (fixtures?.boundary === "tauriIpc") {
    await context.addInitScript(buildIpcStubSource(fixtures.ipc));
  } else if (fixtures?.boundary === "httpFetch") {
    await context.route("**/*", (routeHandler) => {
      const request = routeHandler.request();
      const matcher = matchHttpFixture(fixtures, request.url(), request.method());
      if (matcher) {
        void routeHandler.fulfill({
          status: matcher.status,
          ...(matcher.headers ? { headers: matcher.headers } : {}),
          body: matcher.body,
        });
      } else {
        void routeHandler.continue();
      }
    });
  }
  const page = await context.newPage();
  if (clock) {
    try {
      await page.clock.install();
      await page.clock.setFixedTime(new Date(clock));
    } catch {
    }
  }
  const response = await page.goto(new URL(route, endpoint).href, { waitUntil: "networkidle", timeout: 30_000 });
  if (!response || response.status() >= 500) throw new Error(`preview navigation failed with HTTP ${response?.status() ?? "unknown"}`);
  await page.screenshot({ path: output, fullPage: true, animations: "disabled" });
  const url = page.url();
  await context.close();
  process.stdout.write(JSON.stringify({
    url,
    status: response.status(),
    output,
    fixtureDigest: fixtures ? digestFixtureSet(fixtures) : null,
  }));
} finally {
  await browser.close();
}

function parseViewport(value: string): { width: number; height: number } {
  const [width, height] = value.split("x").map(Number);
  if (typeof width !== "number" || typeof height !== "number"
      || !Number.isInteger(width) || !Number.isInteger(height) || width < 1 || height < 1) {
    throw new Error(`invalid viewport: ${value}`);
  }
  return { width, height };
}
