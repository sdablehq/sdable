import { renderMarkdown } from "./markdownResult";
import { markdownFailure } from "./markdownFailure";
import type { MarkdownRequest, MarkdownReply } from "./markdownWorkerProtocol";
self.onmessage = (event: MessageEvent<MarkdownRequest>) => {
  const { id, source } = event.data;
  let reply: MarkdownReply;
  try {
    reply = { id, tree: renderMarkdown(source) };
  } catch (error) {
    reply = { id, error: markdownFailure(error, "parse-body") };
  }
  self.postMessage(reply);
};
