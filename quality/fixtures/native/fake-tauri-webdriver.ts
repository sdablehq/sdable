import { text } from "node:stream/consumers";
import { createServer } from "node:http";

const portSource = process.argv[2];
const port = Number(portSource === "--port-env" ? process.env.TAURI_WEBDRIVER_PORT : portSource);
const failAction = process.argv[3];
const server = createServer(async (request, response) => {
  const body = await text(request);
  response.setHeader("content-type", "application/json");
  if (request.method === "POST" && request.url === "/session") {
    response.end(JSON.stringify({ value: { sessionId: "fake-session", capabilities: {} } }));
    return;
  }
  if (request.method === "POST" && request.url === "/session/fake-session/execute/async") {
    if (failAction && body.includes(`target.${failAction}()`)) {
      response.end(JSON.stringify({ value: { error: `fake ${failAction} failure` } }));
      return;
    }
    if (body.includes("target.isFullscreen()")) {
      response.end(JSON.stringify({value: failAction === "state" ? {label:"main", isFullscreen:null} : {label:"main", isFullscreen:true, applicationIdentifier:"test.preview", appDataDirectory: failAction === "identity" ? null : "/isolated/test.preview"}}));
      return;
    }
    response.end(JSON.stringify({ value: true }));
    return;
  }
  response.end(JSON.stringify({ value: request.url?.endsWith("/execute/sync") ? true : {} }));
});

server.listen(port, "127.0.0.1", () => process.stdout.write("ready\n"));
