import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { button, experiment, label, read, setup } from "./Experiments.fixture.test";

const html = `<style>
  body{margin:0;height:2000px}#before{height:80px}
  #list{height:220px;overflow:auto}#space{height:60px}
  #product{margin-left:40px;width:50%;height:100px;background:teal}
  #other{height:800px}#nav{position:fixed;left:40px;top:20px;width:180px;height:40px}
</style>
<div id="before"></div><div id="list">
<div id="space"></div><div id="product">Private description<input value="secret-value"></div>
<div id="other"></div></div>
<div id="nav">Navigation</div>
<script>
addEventListener("message", ({data}) => {
  const product = document.getElementById("product");
  const list = document.getElementById("list");
  switch (data) {
    case "scroll": scrollTo(0, 45); break;
    case "inner": list.scrollTop = 30; break;
    case "clip": list.scrollTop = 140; break;
    case "reset": list.scrollTop = 0; break;
    case "shift": document.getElementById("before").style.height = "120px"; break;
    case "fragment": location.hash = "list"; scrollTo(0, 40); break;
    case "away": location.hash = "other-screen"; break;
    case "return": location.hash = ""; scrollTo(0, 40); break;
    case "remove": product.remove(); break;
    case "hide": product.style.opacity = "0"; break;
    case "show": product.style.opacity = "1"; break;
    case "duplicate": product.after(product.cloneNode(true)); break;
    case "reorder": list.insertBefore(document.getElementById("space"), document.getElementById("other")); break;
    case "replace": {
      const copy = product.cloneNode(true);
      copy.style.marginLeft = "100px";
      product.replaceWith(copy);
      break;
    }
    case "ambiguous": product.replaceWith(product.cloneNode(true),product.cloneNode(true)); break;
  }
});
</script>`;

const frame = () => document.querySelector<HTMLIFrameElement>(".experiment-preview iframe")!;
const pin = (index = 0) => document.querySelectorAll<HTMLElement>(".experiment-notes__pin")[index]!;
const region = () => pin().parentElement!;
const dispatch = (name: string) => frame().contentWindow![0]!.postMessage(name, "*");
async function open() {
  const { workspace } = await setup(experiment, true);
  const original = read.getMockImplementation()!;
  read.mockImplementation((command, args) =>
    args.query.kind === "workspace"
      ? Promise.resolve({ files: [{ path: "index.html", content: html }], workspace: [] })
      : original(command, args),
  );
  await button(/Compare/).click();
  await expect.poll(() => !!frame()?.contentWindow?.length).toBe(true);
  expect(frame().contentDocument).toBeNull();
  return () => Object.values(workspace.read("p").preview.annotations)[0]!.rows[0]!;
}

async function draw() {
  await button("标记画面").click();
  const glass = document.querySelector(".area-note__glass")!;
  await userEvent.dragAndDrop(glass, glass, {
    sourcePosition: { x: 150, y: 210 },
    targetPosition: { x: 90, y: 170 },
  });
  await label("标记说明").fill("修改价格");
}
async function save() {
  await button("保存批注").click();
  await expect.poll(() => pin()?.hidden).toBe(false);
}
async function check(x: number, y: number, width = 60) {
  await expect
    .poll(() => {
      if (pin()?.hidden !== false) return null;
      const box = region().getBoundingClientRect();
      const offset = frame().getBoundingClientRect();
      return [Math.round(box.x - offset.x), Math.round(box.y - offset.y), Math.round(box.width)];
    })
    .toEqual([x, y, width]);
}

test("captures the original rectangle on pointer release and follows both scroll roots and reflow", async () => {
  const note = await open();
  await draw();
  dispatch("shift");
  await save();
  await check(90, 210);
  dispatch("hide");
  await expect.poll(() => pin().hidden).toBe(true);
  dispatch("show");
  await check(90, 210);
  const captured = JSON.stringify(note());
  expect(note().capture).toMatchObject({
    entry: "index.html",
    area: { x: 90, y: 170, width: 60, height: 40 },
    anchor: { kind: "web", space: "element", region: { y: 0.3, height: 0.4 } },
  });
  expect(captured).not.toMatch(/secret-value|Private description/);
  dispatch("scroll");
  await check(90, 165);
  dispatch("inner");
  await check(90, 135);
  dispatch("clip");
  await expect.poll(() => pin().hidden).toBe(true);
  dispatch("reset");
  await check(90, 165);
  dispatch("reorder");
  await check(90, 105);
  dispatch("replace");
  await check(150, 105);
  dispatch("remove");
  await expect.poll(() => pin().hidden).toBe(true);
  expect(JSON.stringify(note())).toBe(captured);
  await expect.element(page.getByText("修改价格")).toBeVisible();
});

test("isolates routes, restores the marker and refuses ambiguous replacement nodes", async () => {
  await open();
  await draw();
  await save();
  await check(90, 170);
  dispatch("fragment");
  await check(90, 130);
  dispatch("away");
  await expect.poll(() => pin().hidden).toBe(true);
  dispatch("return");
  await check(90, 130);
  dispatch("ambiguous");
  await expect.poll(() => pin().hidden).toBe(true);
  await expect.element(page.getByText("修改价格")).toBeVisible();
});

test("withdraws a recovered marker if a second matching candidate appears later", async () => {
  await open();
  await draw();
  await save();
  dispatch("replace");
  await check(150, 170);
  dispatch("duplicate");
  await expect.poll(() => pin().hidden).toBe(true);
  await expect.element(page.getByText("修改价格")).toBeVisible();
});

test("tracks a fixed header separately and scales a region when switching to a fitted wide viewport", async () => {
  await open();
  await draw();
  await save();
  const initial = frame().clientWidth;
  await button("标记画面").click();
  await page.getByRole("group", { name: "圈选画面" }).click({ position: { x: 120, y: 40 } });
  await label("标记说明").fill("导航");
  await save();
  dispatch("scroll");
  await check(90, 125);
  await expect.poll(() => pin(1)?.hidden).toBe(false);
  expect(Math.round(pin(1).getBoundingClientRect().bottom - frame().getBoundingClientRect().top)).toBe(40);
  await button("更多操作").click();
  await label("预览尺寸").selectOptions("1440 × 960");
  await expect.poll(() => frame().clientWidth).toBe(1440);
  const scale = frame().getBoundingClientRect().width / 1440;
  await check(
    Math.round((40 + (50 * 1440) / initial) * scale),
    Math.round(125 * scale),
    Math.round(((60 * 1440) / initial) * scale),
  );
});
