import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { AcceptAction } from "./AcceptAction";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
import { CardAcceptAction } from "./CardAcceptAction";
import type { BoardChange } from "../../types/change";
import type { CardActionRun } from "./useCardPreparation";

const owner = vi.hoisted(() => ({
  acceptFromCard: vi.fn(async () => {}),
  accept: vi.fn(async () => {}),
  enter: () => () => {},
  decision: () => ({ eligible: true, checking: false }),
  isExecuting: vi.fn((_target: { id: string }) => false),
}));
vi.mock("./AcceptInteraction", () => ({ useAcceptInteraction: () => owner }));
const host = document.createElement("div");
document.body.append(host);
beforeEach(() => { document.body.append(host);  });
afterEach(async () => { await cleanupReact(); vi.clearAllMocks(); owner.isExecuting.mockReset(); });

test("卡片出现不触发验收读取；点击后先准备目标再进入原验收流程", async () => {
  const change = changeFixture({ id: "c", projectId: "p", stage: "Ready", revision: 1 });
  let resume!: () => void;
  const prepare = vi.fn((_change: BoardChange, run: CardActionRun) => { resume = () => { void run(change, () => true, () => {}); }; });
  (await renderReact(<CardAcceptAction change={change} t={locales["zh-CN"]} pending={false} prepare={prepare} />, { container: host! }));
  expect(owner.acceptFromCard).not.toHaveBeenCalled();
  await page.getByRole("button", { name: locales["zh-CN"].acceptChange, exact: true }).click();
  expect(prepare).toHaveBeenCalledOnce();
  expect(owner.acceptFromCard).not.toHaveBeenCalled();
  resume();
  await vi.waitFor(() => expect(owner.acceptFromCard).toHaveBeenCalledWith(change, expect.any(Function), expect.any(Function)));
});

test("中断计划在卡片上显示恢复入口并使用原目标", async () => {
  const change = changeFixture({ id: "c", projectId: "p", stage: "Ready", revision: 1 });
  const prepare = (_change: BoardChange, run: CardActionRun) => { void run(change, () => true, () => {}); };
  (await renderReact(<CardAcceptAction change={change} t={locales["zh-CN"]} pending={false} recovering prepare={prepare} />, { container: host! }));
  await page.getByRole("button", { name: locales["zh-CN"].recoverAccept, exact: true }).click();
  await vi.waitFor(() => expect(owner.acceptFromCard).toHaveBeenCalledWith(change, expect.any(Function), expect.any(Function)));
});


test.each(["light", "dark"])("验收中在详情和卡片原位禁用，仅淡化表面，%s", async theme => {
  const change = changeFixture({ id: "c", projectId: "p", stage: "Ready", revision: 1 });
  const other = changeFixture({ id: "other", projectId: "p", stage: "Ready", revision: 1 });
  const t = locales[theme === "dark" ? "en-US" : "zh-CN"];
  const prepare = vi.fn();
  const render = async (pending = false) => (await renderReact(<div data-theme={theme}>
    <div aria-label="Detail" className="detail-workspace__header-actions"><AcceptAction target={change} t={t} /></div>
    <div aria-label="Board" className="board-card__actions"><CardAcceptAction change={change} t={t} pending={pending} prepare={prepare} /></div>
    <div aria-label="Other" className="board-card__actions"><CardAcceptAction change={other} t={t} pending={false} prepare={prepare} /></div>
  </div>, { container: host! }));
  const button = (area: string) => host.querySelector<HTMLButtonElement>(`[aria-label="${area}"] button`)!;
  const metrics = (element: HTMLButtonElement) => {
    const { x, y, width, height } = element.getBoundingClientRect();
    const { fontSize, fontWeight, color, paddingInline, borderRadius } = getComputedStyle(element);
    return { x, y, width, height, fontSize, fontWeight, color, paddingInline, borderRadius };
  };
  await render();
  const before = ["Detail", "Board"].map(area => {
    const element = button(area);
    const { backgroundColor, borderColor } = getComputedStyle(element);
    return { metrics: metrics(element), backgroundColor, borderColor };
  });
  owner.isExecuting.mockImplementation(target => target.id === change.id);
  await render(true);
  for (const [index, area] of ["Detail", "Board"].entries()) {
    const element = button(area);
    expect(metrics(element)).toEqual(before[index]!.metrics);
    expect(getComputedStyle(element).backgroundColor).not.toBe(before[index]!.backgroundColor);
    expect(getComputedStyle(element).borderColor).not.toBe(before[index]!.borderColor);
    expect(element.innerText).toBe(t.acceptExecutingLabel);
    expect(element.disabled).toBe(true);
    expect(element.getAttribute("aria-busy")).toBe("true");
    element.focus();
    expect(document.activeElement).not.toBe(element);
    element.click();
  }
  await expect.element(page.getByRole("button", { name: t.acceptExecutingLabel, exact: true }).first()).toBeDisabled();
  expect(host.querySelector(".accept-action__trigger")).toBeNull();
  expect(button("Other").disabled).toBe(false);
  expect(prepare).not.toHaveBeenCalled();
  expect(owner.accept).not.toHaveBeenCalled();

  owner.isExecuting.mockReturnValue(false);
  await render(true);
  await expect.element(page.getByRole("button", { name: t.acceptCheckingLabel, exact: true })).toBeDisabled();
  expect(button("Board").hasAttribute("aria-busy")).toBe(false);
  expect(host.querySelector(".accept-action__trigger")).not.toBeNull();
});
