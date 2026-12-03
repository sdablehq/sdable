import { AppResponseError } from "../../../lib/errors";
import { markdownFailure } from "./markdownFailure";
import type { MarkdownAst } from "./markdownAst";
import type { MarkdownReply, MarkdownRequest } from "./markdownWorkerProtocol";
export type MarkdownWorker = Pick<Worker, "postMessage" | "terminate"> & {
  onmessage: ((event: MessageEvent<MarkdownReply>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
  onmessageerror: ((event: MessageEvent) => void) | null;
};
type Job = {
  request: MarkdownRequest;
  resolve(tree: MarkdownAst): void;
  reject(error: unknown): void;
  release(): void;
};
export class MarkdownWorkerClient {
  private worker: MarkdownWorker | undefined;
  private active: Job | undefined;
  private queue: Job[] = [];
  private sequence = 0;
  constructor(private readonly create: () => MarkdownWorker) {}
  parse(source: string, signal: AbortSignal): Promise<MarkdownAst> {
    return new Promise((resolve, reject) => {
      if (signal.aborted) {
        reject(signal.reason);
        return;
      }
      const abort = () => {
        this.queue = this.queue.filter((value) => value !== job);
        if (this.active === job) {
          this.closeWorker();
          this.active = undefined;
        }
        job.release();
        reject(signal.reason);
        this.start();
      };
      const job: Job = {
        request: { id: ++this.sequence, source },
        resolve,
        reject,
        release: () => signal.removeEventListener("abort", abort),
      };
      signal.addEventListener("abort", abort, { once: true });
      this.queue.push(job);
      this.start();
    });
  }
  private closeWorker(): void {
    if (this.worker) {
      this.worker.onmessage = null;
      this.worker.onerror = null;
      this.worker.onmessageerror = null;
      this.worker.terminate();
      this.worker = undefined;
    }
  }
  private fail(cause: unknown, scenario: string): void {
    const job = this.active;
    this.active = undefined;
    this.closeWorker();
    if (job) {
      job.release();
      job.reject(
        new AppResponseError(markdownFailure(cause, scenario), { cause }),
      );
    }
    this.start();
  }
  private start(): void {
    if (this.active) return;
    const job = this.queue.shift();
    if (!job) return;
    this.active = job;
    try {
      if (!this.worker) {
        const worker = this.create();
        this.worker = worker;
        worker.onmessage = ({ data }) => {
          if (this.worker !== worker || this.active?.request.id !== data.id)
            return;
          const completed = this.active;
          this.active = undefined;
          completed.release();
          if ("error" in data) {
            this.closeWorker();
            completed.reject(new AppResponseError(data.error));
          } else completed.resolve(data.tree);
          this.start();
        };
        worker.onerror = (event) => {
          event.preventDefault();
          this.fail(new Error(event.message), "worker-execution");
        };
        worker.onmessageerror = () =>
          this.fail(new Error("Unreadable Worker response"), "worker-response");
      }
      this.worker.postMessage(job.request);
    } catch (error) {
      this.fail(error, "worker-start-or-send");
    }
  }
}
