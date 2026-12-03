import assert from "node:assert/strict";
import { test } from "vitest";
import { toAppResponseError } from "../../lib/errors.ts";
import { ProjectWindowLayout, type BoardMeasurement, type ProjectWindowDriver, type WindowGeometry, type WindowLayoutState, type WindowPage, type WindowPoint, type WindowSize } from "./projectWindowLayout.ts";

type Operation = "read" | "minimum" | "size" | "position";

class Desktop implements ProjectWindowDriver {
  geometry: WindowGeometry;
  fullscreen = false;
  maximized = false;
  sizes: WindowSize[] = [];
  minimums: WindowSize[] = [];
  positions: WindowPoint[] = [];
  before: Partial<Record<Operation, () => Promise<void>>> = {};
  settles = 0;

  constructor(scale = 1, workArea = { x: 0, y: 0, width: 2400, height: 1400 }, frame = { width: 16, height: 38 }) {
    const inner = { width: 420 * scale, height: 720 * scale };
    this.geometry = { scale, workArea, inner, outer: { width: inner.width + frame.width, height: inner.height + frame.height }, position: { x: workArea.x, y: workArea.y } };
  }
  async isFullscreen() { return this.fullscreen; }
  async setFullscreen(value: boolean) { this.fullscreen = value; }
  async isMaximized() { return this.maximized; }
  async unmaximize() { this.maximized = false; }
  async read() { await this.before.read?.(); return structuredClone(this.geometry); }
  async setMinimum(size: WindowSize) { await this.before.minimum?.(); this.minimums.push({ ...size }); }
  async setSize(size: WindowSize) {
    await this.before.size?.();
    const frame = { width: this.geometry.outer.width - this.geometry.inner.width, height: this.geometry.outer.height - this.geometry.inner.height };
    this.sizes.push({ ...size });
    this.geometry.inner = { ...size };
    this.geometry.outer = { width: size.width + frame.width, height: size.height + frame.height };
  }
  async setPosition(position: WindowPoint) { await this.before.position?.(); this.positions.push({ ...position }); this.geometry.position = { ...position }; }
  async settle() { this.settles += 1; }
  measure(requiredWidth = 1526) { return { viewportWidth: this.geometry.inner.width / this.geometry.scale, requiredWidth }; }
}

function harness(desktop = new Desktop()) {
  const states: WindowLayoutState[] = [];
  const layout = new ProjectWindowLayout(desktop, state => states.push(state));
  return { desktop, layout, states, state: () => { assert.ok(states.length); return states.at(-1)!; } };
}

function page(kind: WindowPage["kind"]): WindowPage { return { kind, measure: null, completed: false }; }
function enterBoard(h: ReturnType<typeof harness>, measure: () => BoardMeasurement | null = () => h.desktop.measure()) {
  const board = page("board");
  h.layout.attach(board, measure);
  h.layout.select(board);
  return board;
}
function insideWorkArea(desktop: Desktop) {
  const { position, outer, workArea } = desktop.geometry;
  assert.ok(position.x >= workArea.x && position.y >= workArea.y);
  assert.ok(position.x + outer.width <= workArea.x + workArea.width);
  assert.ok(position.y + outer.height <= workArea.y + workArea.height);
}
function completed(h: ReturnType<typeof harness>, target: WindowPage) {
  assert.equal(h.state().page, target);
  assert.equal(h.state().busy, false);
  assert.equal(h.state().error, null);
  assert.equal(target.completed, true);
  insideWorkArea(h.desktop);
}
function deferred() {
  let resolve!: () => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<void>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

for (const scale of [1, 1.25, 2]) {
  test(`宽工作区按内容展开，缩放 ${scale}，保留边框及负工作区原点`, async () => {
    const h = harness(new Desktop(scale, { x: -3200, y: -120, width: 4000, height: 2200 }));
    h.desktop.fullscreen = true;
    h.desktop.maximized = true;
    const board = enterBoard(h);
    await h.layout.idle();
    completed(h, board);
    assert.deepEqual(h.desktop.geometry.inner, { width: Math.ceil(1526 * scale), height: 900 * scale });
    assert.equal(h.desktop.fullscreen, false);
    assert.equal(h.desktop.maximized, false);
    assert.ok(h.desktop.geometry.outer.width < h.desktop.geometry.workArea.width);
  });

  test(`窄工作区使用最大可用内尺寸，缩放 ${scale}，最小尺寸也受边框约束`, async () => {
    const h = harness(new Desktop(scale, { x: -900, y: 80, width: 900, height: 600 }));
    const board = enterBoard(h);
    await h.layout.idle();
    completed(h, board);
    assert.deepEqual(h.desktop.geometry.inner, { width: 884, height: 562 });
    assert.deepEqual(h.desktop.minimums.at(-1), { width: 884, height: 562 });
    assert.deepEqual(h.desktop.geometry.position, { x: -900, y: 80 });
    assert.ok(h.desktop.geometry.inner.width / scale < 1526);
  });

  test(`Projects 恢复 420×720 逻辑目标，缩放 ${scale}`, async () => {
    const h = harness(new Desktop(scale, { x: 100, y: -50, width: 4000, height: 2200 }));
    enterBoard(h);
    await h.layout.idle();
    const projects = page("projects");
    h.layout.select(projects);
    await h.layout.idle();
    completed(h, projects);
    assert.deepEqual(h.desktop.geometry.inner, { width: 420 * scale, height: 720 * scale });
    assert.deepEqual(h.desktop.minimums.at(-1), { width: 380 * scale, height: 560 * scale });
  });
}

test("启动 Projects 的目标和最小尺寸同时受小工作区限制", async () => {
  const h = harness(new Desktop(2, { x: 45, y: -75, width: 300, height: 450 }));
  const projects = page("projects");
  h.layout.select(projects);
  await h.layout.idle();
  completed(h, projects);
  assert.deepEqual(h.desktop.geometry.inner, { width: 284, height: 412 });
  assert.deepEqual(h.desktop.minimums.at(-1), { width: 284, height: 412 });
});

test("四栏布局等待有效测量，并随响应式侧栏重排收敛", async () => {
  const h = harness();
  const board = page("board");
  h.layout.select(board);
  await h.layout.idle();
  assert.equal(board.completed, false);
  assert.equal(h.desktop.sizes.length, 0);
  let samples = 0;
  h.layout.attach(board, () => {
    if (++samples === 1) return null;
    return h.desktop.measure(h.desktop.geometry.inner.width < 1000 ? 1090 : 1526);
  });
  await h.layout.idle();
  completed(h, board);
  assert.ok(h.desktop.sizes.some(size => size.width === 1090));
  assert.equal(h.desktop.geometry.inner.width, 1526);
});

test("首次完成后重新挂接及页面往返保留手动尺寸，新的 Projects→Board 再计算", async () => {
  const h = harness();
  const board = enterBoard(h);
  await h.layout.idle();
  await h.desktop.setSize({ width: 800, height: 650 });
  const writes = h.desktop.sizes.length;
  const detach = h.layout.attach(board, () => h.desktop.measure(1800));
  detach();
  h.layout.select(null);
  h.layout.select(board);
  h.layout.attach(board, () => h.desktop.measure(1800));
  await h.layout.idle();
  assert.deepEqual(h.desktop.geometry.inner, { width: 800, height: 650 });
  assert.equal(h.desktop.sizes.length, writes);
  const projects = page("projects");
  h.layout.select(projects);
  await h.layout.idle();
  completed(h, projects);
  const next = enterBoard(h, () => h.desktop.measure(1700));
  await h.layout.idle();
  completed(h, next);
  assert.equal(h.desktop.geometry.inner.width, 1700);
});

for (const operation of ["read", "minimum", "size", "position"] as const) {
  test(`${operation} 失败保留原错误、未完成状态，重试失败仍可见且随后成功`, async () => {
    const h = harness();
    const failure = toAppResponseError(new Error(`native ${operation} rejected`), "原生窗口失败");
    h.desktop.before[operation] = async () => { throw failure; };
    const board = enterBoard(h);
    await h.layout.idle();
    assert.equal(h.state().error, failure);
    assert.equal(h.state().busy, false);
    assert.equal(board.completed, false);
    if (operation === "size") assert.ok(h.desktop.minimums.length > 0);
    if (operation === "position") assert.equal(h.desktop.geometry.inner.width, 1526);
    h.layout.retry();
    await h.layout.idle();
    assert.equal(h.state().error, failure);
    assert.equal(board.completed, false);
    delete h.desktop.before[operation];
    h.desktop.geometry.workArea = { x: -1800, y: 75, width: 1800, height: 1050 };
    h.layout.retry();
    await h.layout.idle();
    completed(h, board);
  });
}

test("原生原始诊断在窗口边界包装后可沿 cause 读取", async () => {
  const h = harness();
  const original = new Error("monitor query unavailable");
  h.desktop.before.read = async () => { throw original; };
  const board = enterBoard(h);
  await h.layout.idle();
  assert.equal(board.completed, false);
  const error = h.state().error;
  assert.ok(error instanceof Error);
  assert.equal(error.cause, original);
  assert.match(error.message, /工作区/);
});

for (const outcome of ["success", "failure"] as const) {
  test(`旧 Board 在途尺寸请求迟到 ${outcome}，最终收敛新 Projects 且不投影旧错误`, async () => {
    const h = harness();
    const entered = deferred();
    const finish = deferred();
    h.desktop.before.size = async () => {
      delete h.desktop.before.size;
      entered.resolve();
      await finish.promise;
    };
    const old = enterBoard(h);
    await entered.promise;
    const projects = page("projects");
    h.layout.select(projects);
    if (outcome === "success") finish.resolve();
    else finish.reject(new Error("old resize failed"));
    await h.layout.idle();
    completed(h, projects);
    assert.equal(old.completed, false);
    assert.deepEqual(h.desktop.geometry.inner, { width: 420, height: 720 });
    assert.ok(h.states.filter(state => state.page === projects).every(state => state.error === null));
  });
}

test("挂接替换后旧清理不使新测量失效，当前卸载后的迟到结果不能完成旧页面", async () => {
  const h = harness();
  const board = page("board");
  const oldDetach = h.layout.attach(board, () => h.desktop.measure(1000));
  const currentDetach = h.layout.attach(board, () => h.desktop.measure(1600));
  oldDetach();
  h.layout.select(board);
  await h.layout.idle();
  completed(h, board);
  assert.equal(h.desktop.geometry.inner.width, 1600);
  currentDetach();

  const entered = deferred();
  const finish = deferred();
  h.desktop.before.read = async () => {
    delete h.desktop.before.read;
    entered.resolve();
    await finish.promise;
  };
  const pending = page("board");
  const detach = h.layout.attach(pending, () => h.desktop.measure(1800));
  h.layout.select(pending);
  await entered.promise;
  detach();
  finish.resolve();
  await h.layout.idle();
  assert.equal(pending.completed, false);
  assert.equal(h.state().error, null);
  h.layout.attach(pending, () => h.desktop.measure(1750));
  await h.layout.idle();
  completed(h, pending);
  assert.equal(h.desktop.geometry.inner.width, 1750);
});

test("旧测量等待被新页面取代，迟到的无效测量不完成或污染新 Board", async () => {
  const h = harness();
  const entered = deferred();
  const finish = deferred();
  let gated = false;
  const settle = h.desktop.settle.bind(h.desktop);
  h.desktop.settle = async () => {
    await settle();
    if (gated) { gated = false; entered.resolve(); await finish.promise; }
  };
  const old = enterBoard(h, () => { gated = true; return null; });
  await entered.promise;
  const projects = page("projects");
  h.layout.select(projects);
  const next = enterBoard(h, () => h.desktop.measure(1650));
  finish.resolve();
  await h.layout.idle();
  completed(h, next);
  assert.equal(old.completed, false);
  assert.equal(h.desktop.geometry.inner.width, 1650);
  assert.ok(h.states.filter(state => state.page === next).every(state => state.error === null));
});

test("尺寸请求返回成功但原生读回未达目标，不得标记完成，恢复后可重试", async () => {
  const h = harness();
  const resize = h.desktop.setSize.bind(h.desktop);
  h.desktop.setSize = async () => {};
  const board = enterBoard(h);
  await h.layout.idle();
  assert.equal(board.completed, false);
  assert.equal(h.state().busy, false);
  assert.ok(h.state().error);
  assert.deepEqual(h.desktop.geometry.inner, { width: 420, height: 720 });
  h.desktop.setSize = resize;
  h.layout.retry();
  await h.layout.idle();
  completed(h, board);
});

test("测量持续缺失或与当前窗口不符时保留失败，重新获得有效测量后恢复", async () => {
  for (const invalid of [null, { viewportWidth: 10, requiredWidth: 1526 }]) {
    const h = harness();
    let valid = false;
    const board = enterBoard(h, () => valid ? h.desktop.measure() : invalid);
    await h.layout.idle();
    assert.equal(board.completed, false);
    assert.equal(h.state().busy, false);
    assert.ok(h.state().error);
    assert.equal(h.desktop.sizes.length, 0);
    valid = true;
    h.layout.retry();
    await h.layout.idle();
    completed(h, board);
  }
});

test("响应式布局持续改变不能宣称收敛，稳定后按当前内容重试", async () => {
  const h = harness();
  let stable = false;
  const board = enterBoard(h, () => h.desktop.measure(stable ? 1500 : h.desktop.geometry.inner.width < 1500 ? 1700 : 1200));
  await h.layout.idle();
  assert.equal(board.completed, false);
  assert.equal(h.state().busy, false);
  assert.ok(h.state().error);
  stable = true;
  h.layout.retry();
  await h.layout.idle();
  completed(h, board);
  assert.equal(h.desktop.geometry.inner.width, 1500);
});
