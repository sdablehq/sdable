import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors.ts";

export type WindowSize = { width: number; height: number };
export type WindowPoint = { x: number; y: number };
export type WindowGeometry = {
  scale: number;
  workArea: WindowSize & WindowPoint;
  inner: WindowSize;
  outer: WindowSize;
  position: WindowPoint;
};
export type BoardMeasurement = { viewportWidth: number; requiredWidth: number };
export type WindowPage = {
  kind: "projects" | "board";
  measure: (() => BoardMeasurement | null) | null;
  completed: boolean;
};
export interface ProjectWindowDriver {
  isFullscreen(): Promise<boolean>;
  setFullscreen(value: boolean): Promise<void>;
  isMaximized(): Promise<boolean>;
  unmaximize(): Promise<void>;
  read(): Promise<WindowGeometry>;
  setMinimum(size: WindowSize): Promise<void>;
  setSize(size: WindowSize): Promise<void>;
  setPosition(position: WindowPoint): Promise<void>;
  settle(): Promise<void>;
}

export function projectWindowTarget(kind: WindowPage["kind"], geometry: WindowGeometry, contentWidth = 420) {
  const { scale, workArea, inner, outer } = geometry;
  const frame = { width: outer.width - inner.width, height: outer.height - inner.height };
  if (![scale, workArea.width, workArea.height, inner.width, inner.height, contentWidth].every(value => Number.isFinite(value) && value > 0)
    || ![workArea.x, workArea.y, frame.width, frame.height].every(Number.isFinite)
    || frame.width < 0 || frame.height < 0) throw new Error("窗口工作区或边框尺寸无效");
  const available = { width: Math.floor(workArea.width - frame.width), height: Math.floor(workArea.height - frame.height) };
  if (available.width <= 0 || available.height <= 0) throw new Error("当前工作区无法容纳窗口边框");
  const minimum = { width: Math.min(Math.floor((kind === "projects" ? 380 : 1024) * scale), available.width),
    height: Math.min(Math.floor((kind === "projects" ? 560 : 680) * scale), available.height) };
  const size = { width: Math.min(Math.ceil((kind === "projects" ? 420 : contentWidth) * scale), available.width),
    height: Math.min(Math.ceil((kind === "projects" ? 720 : 900) * scale), available.height) };
  minimum.width = Math.min(minimum.width, size.width);
  minimum.height = Math.min(minimum.height, size.height);
  return { size, minimum };
}

export type WindowLayoutState = { page: WindowPage | null; busy: boolean; error: ApplicationCommandError | null };
const superseded = Symbol("superseded window target");

export class ProjectWindowLayout {
  private page: WindowPage | null = null;
  private revision = 0;
  private tail = Promise.resolve();
  private state: WindowLayoutState = { page: null, busy: false, error: null };
  private readonly driver: ProjectWindowDriver;
  private readonly publish: (state: WindowLayoutState) => void;

  constructor(driver: ProjectWindowDriver, publish: (state: WindowLayoutState) => void) {
    this.driver = driver;
    this.publish = publish;
  }

  select(page: WindowPage | null) {
    if (this.page === page) return;
    this.page = page;
    this.invalidate();
    this.schedule();
  }

  attach(page: WindowPage, measure: () => BoardMeasurement | null): () => void {
    page.measure = measure;
    if (this.page === page && !page.completed) { this.invalidate(); this.schedule(); }
    return () => {
      if (page.measure !== measure) return;
      page.measure = null;
      if (this.page === page) this.invalidate();
    };
  }

  retry() {
    if (!this.state.error || this.state.busy) return;
    this.schedule();
  }

  async idle() { await this.tail; }

  private update(busy: boolean, error: ApplicationCommandError | null) {
    this.state = { page: this.page, busy, error };
    this.publish(this.state);
  }

  private invalidate() { this.revision += 1; this.update(false, null); }

  private schedule() {
    const page = this.page;
    if (!page || page.completed || (page.kind === "board" && !page.measure)) return;
    const revision = ++this.revision;
    const current = () => this.page === page && this.revision === revision;
    this.update(true, this.state.error);
    this.tail = this.tail.then(async () => {
      if (!current()) return;
      const check = () => { if (!current()) throw superseded; };
      const step = async <T>(operation: string, run: () => Promise<T>): Promise<T> => {
        check();
        try { const value = await run(); check(); return value; }
        catch (cause) {
          check();
          throw toAppResponseError(cause, `窗口调整失败：${operation}`, { module: "projectWindowLayout", operation, page: page.kind });
        }
      };
      try {
        await this.adjust(page, step, check);
        check();
        page.completed = true;
        this.update(false, null);
      } catch (error) {
        if (!current() || error === superseded) return;
        this.update(false, toAppResponseError(error, "窗口调整未完成，请重试"));
      }
    });
  }

  private async adjust(page: WindowPage, step: <T>(operation: string, run: () => Promise<T>) => Promise<T>, check: () => void) {
    const driver = this.driver;
    const waitFor = async <T>(operation: string, read: () => Promise<T>, ready: (value: T) => boolean): Promise<T> => {
      for (let attempt = 0; attempt < 100; attempt += 1) {
        const value = await step(operation, read);
        if (ready(value)) return value;
        await step("等待窗口布局", () => driver.settle());
      }
      return step(operation, async () => { throw new Error(`${operation}：操作后未达到目标状态`); });
    };
    if (await step("读取全屏状态", () => driver.isFullscreen())) await step("退出全屏", () => driver.setFullscreen(false));
    await waitFor("等待普通窗口", () => driver.isFullscreen(), value => !value);
    if (await step("读取最大化状态", () => driver.isMaximized())) await step("取消最大化", () => driver.unmaximize());
    await waitFor("等待取消最大化", () => driver.isMaximized(), value => !value);

    for (let pass = 0; pass < 8; pass += 1) {
      await step("等待页面布局", () => driver.settle());
      const geometry = await step("读取当前显示器工作区", () => driver.read());
      const measurement = page.kind === "board" ? await waitFor("测量四栏布局", async () => page.measure?.() ?? null,
        value => value !== null && value.requiredWidth > 0 && Math.abs(value.viewportWidth * geometry.scale - geometry.inner.width) <= geometry.scale) : null;
      const target = await step("计算窗口尺寸", async () => projectWindowTarget(page.kind, geometry, measurement?.requiredWidth));
      await step("设置最小尺寸", () => driver.setMinimum(target.minimum));
      const sameSize = (value: WindowGeometry) => Math.abs(value.inner.width - target.size.width) <= 1 && Math.abs(value.inner.height - target.size.height) <= 1;
      if (!sameSize(geometry)) await step("设置窗口尺寸", () => driver.setSize(target.size));
      const resized = await waitFor("核对窗口尺寸", () => driver.read(), sameSize);
      const { workArea, outer } = resized;
      const position = { x: Math.floor(workArea.x + (workArea.width - outer.width) / 2), y: Math.floor(workArea.y + (workArea.height - outer.height) / 2) };
      await step("定位窗口到工作区", () => driver.setPosition(position));
      const final = await waitFor("核对窗口位置", () => driver.read(), value => Math.abs(value.position.x - position.x) <= 1 && Math.abs(value.position.y - position.y) <= 1);
      if (final.position.x < final.workArea.x - 1 || final.position.y < final.workArea.y - 1
        || final.position.x + final.outer.width > final.workArea.x + final.workArea.width + 1
        || final.position.y + final.outer.height > final.workArea.y + final.workArea.height + 1) continue;
      if (page.kind === "projects") return;
      await step("等待四栏重排", () => driver.settle());
      const after = await step("重新测量四栏", async () => page.measure?.() ?? null);
      check();
      if (!after || after.requiredWidth <= 0 || Math.abs(after.viewportWidth * final.scale - final.inner.width) > final.scale) continue;
      const desired = await step("核对内容所需尺寸", async () => projectWindowTarget(page.kind, final, after.requiredWidth));
      if (Math.abs(final.inner.width - desired.size.width) <= 1 && Math.abs(final.inner.height - desired.size.height) <= 1) return;
    }
    await step("核对最终布局", async () => { throw new Error("响应式布局或工作区持续变化，窗口调整尚未完成"); });
  }
}
