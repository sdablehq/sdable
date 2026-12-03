import MarkdownWorker from "./markdown.worker?worker&inline";
import { MarkdownWorkerClient } from "./markdownWorkerClient";
const client = new MarkdownWorkerClient(() => new MarkdownWorker());
export function executeMarkdown(source: string, signal: AbortSignal) {
  return client.parse(source, signal);
}
