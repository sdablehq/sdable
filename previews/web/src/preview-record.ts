import { existsSync } from "node:fs";
import { withWriterLease } from "@sdable/node-operations/writer-lease";
import { publishBytes } from "@sdable/node-operations/publication";
import { pathToFileURL } from "node:url";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  buildFixtureSetFromResponses,
  digestFixtureSet,
  validateFixtureSet,
  type RecordedHttpResponse,
} from "./preview-fixtures.ts";

const [endpoint, route, output] = process.argv.slice(2);
if (!endpoint || !route?.startsWith("/") || !output) throw new Error("usage: preview-record <endpoint> </route> <output.json>");
const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const corePath = process.env.SDABLE_PLAYWRIGHT_CORE || join(scriptDirectory, "playwright-core", "index.mjs");
const { chromium } = await import(pathToFileURL(corePath).href) as typeof import("playwright-core");
const browser = await chromium.launch({ headless: true });
try {
  const context = await browser.newContext({ viewport: { width: 1440, height: 960 }, deviceScaleFactor: 1 });
  const page = await context.newPage();
  const responses: RecordedHttpResponse[] = [];
  page.on("response", async (response) => {
    const contentType = response.headers()["content-type"] ?? "";
    if (!contentType.includes("json")) return;
    if (!response.url().startsWith(endpoint)) return;
    let body = "";
    try {
      body = await response.text();
    } catch {
      return;
    }
    responses.push({
      url: response.url(),
      method: response.request().method(),
      status: response.status(),
      headers: response.headers(),
      body,
    });
  });
  const response = await page.goto(new URL(route, endpoint).href, { waitUntil: "networkidle", timeout: 30_000 });
  if (!response || response.status() >= 500) throw new Error(`recording navigation failed with HTTP ${response?.status() ?? "unknown"}`);
  await context.close();
  const set = buildFixtureSetFromResponses(responses);
  const check = validateFixtureSet(set);
  if (!check.ok) throw new Error(`recording produced no usable fixture set: ${check.error}`);
  await withWriterLease(output, () => publishBytes(output, JSON.stringify(set, null, 2) + "\n", { mode: existsSync(output) ? "replace" : "createNew" }), {
    helperPath: join(scriptDirectory, "..", "service-bundle", process.platform === "win32" ? "bundle-writer-lock.exe" : "bundle-writer-lock"),
  });
  process.stdout.write(JSON.stringify({ count: set.http.length, digest: digestFixtureSet(set), output }));
} finally {
  await browser.close();
}
