import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { Tooltip } from "@base-ui/react/tooltip";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { TooltipIcon } from "../../components/ui/TooltipIcon";
import { BoardSegments, useInitiativeHighlight } from "../initiative/BoardSegments";
import "../../styles/app.scss";
import "../initiative/initiative.scss";

const originalMotion = document.documentElement.dataset.reducedMotion;
afterEach(async () => {
  await cleanup();
  if (originalMotion === undefined) delete document.documentElement.dataset.reducedMotion;
  else document.documentElement.dataset.reducedMotion = originalMotion;
});

function Segments() {
  const highlight = useInitiativeHighlight();
  const cards = ["A", "B", "A", "B"].map((id, index) => ({
    change: { ...changeFixture({ id: String(index), projectId: "P", stage: "Draft" }), hasDescription: true },
    initiative: { initiativeId: id, title: "专项 " + id, number: id === "A" ? 1 : 2 },
  }));
  return <Tooltip.Provider>
    <button type="button">列表</button>
    <BoardSegments pages={[cards]} highlight={highlight} locale="zh-CN" canInclude={false} onInclude={vi.fn()} onOpen={vi.fn()}
      renderCard={card => <button key={card.change.id} type="button" className="board-card-shell">{card.change.id}</button>} />
  </Tooltip.Provider>;
}

test.each([false, true])("两个多段专项按最近输入联动，退出恢复另一路，减少动态=%s", async reduced => {
  document.documentElement.dataset.reducedMotion = String(reduced);
  const { container } = await render(<Segments />);
  const segments = [...container.querySelectorAll<HTMLElement>(".board-initiative-card")];
  const entries = [...container.querySelectorAll<HTMLElement>(".board-initiative-card__open")];
  const cards = [...container.querySelectorAll<HTMLElement>(".board-card-shell")];
  const start = container.querySelector("button")!;
  expect(entries.map(entry => entry.textContent)).toEqual(["#1", "#2", "#1", "#2"]);
  async function check(index: number) {
    const current = segments[index];
    const expected = segments.filter(segment => segment.dataset.initiative === current?.dataset.initiative);
    await vi.waitFor(() => {
      expect(segments.filter(node => node.hasAttribute("data-linked"))).toEqual(expected);
      expect(segments.filter(node => node.hasAttribute("data-current"))).toEqual(current ? [current] : []);
      expect(segments.filter(node => getComputedStyle(node).transform !== "none")).toEqual(current && !reduced ? [current] : []);
    });
    if (current) expect(getComputedStyle(current).backgroundColor).not.toBe(getComputedStyle(segments[(index + 1) % 4]!).backgroundColor);
  }
  start.focus();
  await userEvent.hover(entries[0]!);
  await check(0);
  await userEvent.tab();
  await userEvent.tab();
  await userEvent.tab();
  expect(document.activeElement).toBe(entries[1]);
  await check(1);
  await vi.waitFor(() => expect(document.querySelector(".tooltip-icon__popup")?.textContent).toBe("专项 B"));
  await userEvent.hover(cards[0]!);
  await check(0);
  expect(getComputedStyle(cards[0]!).transform === "none").toBe(reduced);
  await userEvent.hover(start);
  await check(1);
  await userEvent.hover(entries[3]!);
  await check(3);
  await userEvent.tab();
  await userEvent.tab();
  expect(document.activeElement).toBe(entries[2]);
  await check(2);
  entries[2]!.blur();
  await check(3);
  await userEvent.hover(start);
  await check(-1);
});

function MemberCards() {
  const highlight = useInitiativeHighlight();
  const initiative = { initiativeId: "A", title: "专项 A", number: 1 };
  const member = (id: string) => ({
    change: { ...changeFixture({ id, projectId: "P", stage: "Draft" }), hasDescription: true },
    initiative,
  });
  return <Tooltip.Provider>
    <button type="button">列表</button>
    <BoardSegments pages={[[member("A1"), member("A2")], [member("A3")]]}
      highlight={highlight} locale="zh-CN" canInclude={false} onInclude={vi.fn()} onOpen={vi.fn()}
      renderCard={({ change }) => <article className="board-card-shell" key={change.id}>
        <button type="button" className="board-card">{change.id}</button>
      </article>} />
  </Tooltip.Provider>;
}

test.each([false, true])("同段双卡和跨段成员只抬升最近键鼠指向的一张卡，减少动态=%s", async reduced => {
  document.documentElement.dataset.reducedMotion = String(reduced);
  const { container } = await render(<MemberCards />);
  const start = container.querySelector("button")!;
  const segments = [...container.querySelectorAll<HTMLElement>(".board-initiative-card")];
  const cards = [...container.querySelectorAll<HTMLElement>(".board-initiative-card > .board-card-shell")];
  const buttons = cards.map(card => card.querySelector("button")!);
  expect(segments.map(segment => segment.querySelectorAll(".board-card-shell").length)).toEqual([2, 1]);
  const transforms = () => cards.map(card => getComputedStyle(card).transform);
  async function check(index: number) {
    const expected = cards.map((_, i) => !reduced && index === i ? "matrix(1, 0, 0, 1, 0, -2)" : "none");
    await vi.waitFor(() => expect(transforms()).toEqual(expected));
    expect(segments.map(segment => segment.hasAttribute("data-linked"))).toEqual([index >= 0, index >= 0]);
    expect(segments.map(segment => segment.hasAttribute("data-current"))).toEqual([index === 0 || index === 1, index === 2]);
    console.info("member lift", reduced, index, JSON.stringify(transforms()));
  }
  await userEvent.hover(start);
  start.focus();
  await userEvent.tab();
  await userEvent.tab();
  expect(document.activeElement).toBe(buttons[0]);
  await check(0);
  await userEvent.hover(buttons[1]!);
  expect(document.activeElement).toBe(buttons[0]);
  await check(1);
  await userEvent.tab();
  await userEvent.tab({ shift: true });
  expect(document.activeElement).toBe(buttons[0]);
  expect(cards[1]!.matches(":hover")).toBe(true);
  await check(0);
  await userEvent.hover(buttons[1]!, { position: { x: 10, y: 8 } });
  await check(1);
  await userEvent.hover(buttons[2]!);
  await check(2);
  await userEvent.hover(start);
  await check(0);
  start.focus();
  await check(-1);
});

test("默认提示和说明触发器的热区独立于小字形，键盘和悬停可读", async () => {
  const { container } = await render(<Tooltip.Provider>
    <button type="button">起点</button>
    <TooltipIcon label="不可用" tone="warning" />
    <TooltipIcon label="说明" icon="ⓘ" content="详细说明" />
  </Tooltip.Provider>);
  container.querySelector("button")!.focus();
  for (const trigger of container.querySelectorAll<HTMLElement>(".tooltip-icon")) {
    await userEvent.tab();
    expect(document.activeElement).toBe(trigger);
    const box = trigger.getBoundingClientRect();
    expect([box.width, box.height]).toEqual([24, 24]);
    expect(getComputedStyle(trigger).outlineOffset).toBe("2px");
    const glyph = trigger.querySelector(".tooltip-icon__glyph")!;
    expect(glyph.getBoundingClientRect().width).toBeLessThan(24);
    expect(document.elementFromPoint(box.left + 2, box.top + 2)).toBe(trigger);
    const expected = trigger.textContent === "!" ? "不可用" : "详细说明";
    await vi.waitFor(() => expect(document.querySelector(".tooltip-icon__popup:not([data-ending-style])")?.textContent).toBe(expected));
    await userEvent.keyboard("{Escape}");
  }
  document.querySelector<HTMLElement>(".tooltip-icon:focus")?.blur();
  const warning = container.querySelector<HTMLElement>(".tooltip-icon--warning")!;
  await userEvent.hover(warning, { position: { x: 2, y: 2 } });
  await vi.waitFor(() => expect(document.querySelector(".tooltip-icon__popup:not([data-ending-style])")?.textContent).toBe("不可用"));
  await userEvent.unhover(warning);
});
