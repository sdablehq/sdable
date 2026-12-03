import { browserFixtureConfig, prepareBrowserFixture } from "../../../../config/browser-fixture.ts";

export async function startProjectScopeServer() {
  const server = await prepareBrowserFixture(browserFixtureConfig(new URL("./scope-entry.tsx", import.meta.url)));
  return { url: server.resolvedUrls!.local[0]! + "?scenario=evidence-long", close: () => server.close() };
}
