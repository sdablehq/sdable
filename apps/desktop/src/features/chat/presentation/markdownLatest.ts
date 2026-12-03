export type MarkdownPreparation<T> = {
  source: string;
  run(signal: AbortSignal): T | Promise<T>;
  done(value: T): void;
  failed(error: unknown): void;
};
export class LatestMarkdown<T> {
  private pending: MarkdownPreparation<T> | undefined;
  private active: AbortController | undefined;
  private source: string | undefined;
  private closed = false;
  submit(request: MarkdownPreparation<T>): void {
    if (this.closed) return;
    if (this.source !== undefined && !request.source.startsWith(this.source)) {
      this.active?.abort();
      this.active = undefined;
    }
    this.source = request.source;
    this.pending = request;
    this.start();
  }
  private start(): void {
    if (this.closed || this.active || !this.pending) return;
    const request = this.pending;
    this.pending = undefined;
    const controller = new AbortController();
    this.active = controller;
    void Promise.resolve()
      .then(() => {
        if (controller.signal.aborted) return undefined;
        return request.run(controller.signal);
      })
      .then(
        (value) => {
          if (!controller.signal.aborted && value !== undefined)
            request.done(value);
        },
        (error) => {
          if (!controller.signal.aborted) request.failed(error);
        },
      )
      .finally(() => {
        if (this.active === controller) this.active = undefined;
        this.start();
      });
  }
  dispose(): void {
    this.closed = true;
    this.pending = undefined;
    this.active?.abort();
    this.active = undefined;
  }
}
