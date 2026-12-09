import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
import "../../styles/edit-decision-group.scss";
import { cdp, page, userEvent } from "vitest/browser";
import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { applicationStore } from "../../state/application/applicationStore";
import { clearMocks, mockIPC as installIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import type { invoke } from "@tauri-apps/api/core";
import { Tooltip } from "@base-ui/react/tooltip";
import { ManagedMergedBadge, ManagedQueueBadge, OrchestrationControls, PreparedCheckbox } from "./OrchestrationControls";
import type { Projection } from "./store";
import { acceptPreflightFixture } from "../../../../../quality/fixtures/data/domain-data";
import { orchestrationCopy } from "./orchestrationCopy";
const { prepared: PREPARED_LABEL, preparedHelp: PREPARED_HELP } = orchestrationCopy["zh-CN"];
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ActionButton } from "../../components/ui/ActionButton";
function mockIPC(respond: Parameters<typeof installIPC>[0]) {
  installIPC(async (command, args) => command === "get_orchestration_queue" ? [] : respond(command, args), { shouldMockEvents: true });
}

let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();vi.useRealTimers();vi.restoreAllMocks();clearMocks();document.documentElement.removeAttribute("data-theme");document.documentElement.style.removeProperty("--appearance-ui-size"); });
async function mount(node: React.ReactNode) { container=document.createElement("div");document.body.append(container);(await renderReact(<Tooltip.Provider>{node}</Tooltip.Provider>, { container: container! })); }
type Fixture = Omit<Projection, "snapshot"> & {
  snapshot: Projection["snapshot"] & { markers: { changeId: string; marked: boolean; revision: number }[] };
  merged: { changeId: string; commandId: string }[];
};
function projection(projectId: string): Fixture {return {snapshot:{configuration:{projectId,revision:0,workLimit:2,blockedLimit:2,authorization:null},tasks:[],requests:[],markers:[],backpressure:false,humanStartCount:0},paused:true,failure:null,merged:[]};}
function checkbox(index=0){return container!.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')[index]!;}
test("双入口保持权威旧值，忙碌时只保存一次，成功后同步，失败后仍可重试", async()=>{
 const projectId=crypto.randomUUID();const change={id:"change",projectId,revision:1,stage:"Draft" as const};const value=projection(projectId);let save:((v:unknown)=>void)|undefined;let reject=false;let calls=0;
 mockIPC((command,args)=>{
  if(command==="get_managed_card_markers")return {prepared:structuredClone(value.snapshot.markers),merged:[]};
  if(command==="get_projection_invalidation_revision")return 0;
  if(command==="set_change_prepared"){calls++;if(reject)return Promise.reject(new Error("实际保存失败"));return new Promise(resolve=>{save=()=>{value.snapshot.markers=[{changeId:"change",marked:Boolean((args as {marked:boolean}).marked),revision:1}];resolve(value.snapshot.markers[0]);};});}
  return 1;
 });
 let navigations=0;await mount(<div onClick={()=>navigations++}><PreparedCheckbox change={change}/><PreparedCheckbox change={change}/></div>);
 await expect.poll(()=>checkbox().disabled).toBe(false);checkbox().click();
 await expect.poll(()=>calls).toBe(1);expect(checkbox().checked).toBe(false);expect(checkbox(1).disabled).toBe(true);checkbox(1).click();expect(calls).toBe(1);expect(navigations).toBe(0);
 save?.(null);await expect.poll(()=>checkbox(1).checked).toBe(true);await expect.poll(()=>checkbox().disabled).toBe(false);
 reject=true;checkbox().click();await expect.poll(()=>calls).toBe(2);await expect.poll(()=>checkbox().disabled).toBe(false);expect(checkbox().checked).toBe(true);expect(checkbox(1).checked).toBe(true);
});
test("Board 只暴露可访问勾选框，详情保留标签、说明与真实勾选值", async()=>{
 const projectId=crypto.randomUUID();const change={id:"change",projectId,revision:1,stage:"Draft" as const};const value=projection(projectId);
 value.snapshot.markers=[{changeId:"change",marked:true,revision:1}];let saves=0;
 mockIPC((command,args)=>{if(command==="get_managed_card_markers")return {prepared:structuredClone(value.snapshot.markers),merged:[]};if(command==="get_projection_invalidation_revision")return 0;if(command==="set_change_prepared"){saves++;value.snapshot.markers=[{changeId:"change",marked:Boolean((args as {marked:boolean}).marked),revision:2}];return value.snapshot.markers[0];}return 1;});
 let navigations=0;await mount(<div onClick={()=>navigations++}><PreparedCheckbox change={change} presentation="board"/><PreparedCheckbox change={change}/></div>);
 await expect.poll(()=>container!.querySelectorAll<HTMLInputElement>('input[type="checkbox"]:not(:disabled)').length).toBe(2);
 const board=container!.querySelector<HTMLElement>(".prepared-control--board")!;
 const detail=container!.querySelector<HTMLElement>(".prepared-control--detail")!;
 expect(board.querySelector(".prepared-control__text")).toBeNull();
 expect(board.querySelector(".tooltip-icon")).toBeNull();
 expect(board.querySelector("[title]")).toBeNull();
 expect(board.querySelector(".prepared-control__input")!.getAttribute("aria-describedby")).toBeNull();
 expect(board.querySelector("label")!.textContent).toBe(PREPARED_LABEL);
 expect(detail.querySelector(".prepared-control__text")!.textContent).toBe(PREPARED_LABEL);
 expect(detail.querySelector(".tooltip-icon")!.getAttribute("aria-label")).toBe(PREPARED_LABEL);
 expect(detail.querySelector(".tooltip-icon")!.textContent).toBe("ⓘ");
 const describedBy=detail.querySelector(".prepared-control__input")!.getAttribute("aria-describedby")!;
 expect(document.getElementById(describedBy)!.textContent).toBe(PREPARED_HELP);
 expect(PREPARED_HELP).toContain("标记此草稿已完成准备");
 expect(PREPARED_HELP).toContain("保存有效方案");
 expect(PREPARED_HELP).toContain("使用启动时最新保存的内容");
 expect(PREPARED_HELP).not.toContain("系统校验");
 const boardInput=board.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
 expect(boardInput.checked).toBe(true);
 boardInput.click();
 await expect.poll(()=>boardInput.checked).toBe(false);
 await expect.poll(()=>detail.querySelector<HTMLInputElement>('input[type="checkbox"]')!.checked).toBe(false);
 expect(saves).toBe(1);
 expect(navigations).toBe(0);
});
test("非 Draft 在两个入口都不渲染准备 checkbox", async()=>{
 const projectId=crypto.randomUUID();const value=projection(projectId);
 mockIPC(command=>command==="get_orchestration"?structuredClone(value):command==="get_projection_invalidation_revision"?0:1);
 await mount(<><PreparedCheckbox change={{id:"change",projectId,revision:1,stage:"Running"}} presentation="board"/><PreparedCheckbox change={{id:"change",projectId,revision:1,stage:"Running"}}/></>);
 await expect.poll(()=>container!.querySelectorAll('input[type="checkbox"]').length).toBe(0);
 expect(container!.querySelector(".prepared-control")).toBeNull();
 expect(container!.textContent).toBe("");
});
test("两入口使用同一出框青色勾形，焦点、禁用与忙碌状态可辨认", async()=>{
 const projectId=crypto.randomUUID();const change={id:"change",projectId,revision:1,stage:"Draft" as const};const value=projection(projectId);
 value.snapshot.markers=[{changeId:"change",marked:true,revision:1}];
 let finish:(()=>void)|undefined;
 mockIPC((command,args)=>{if(command==="get_managed_card_markers")return {prepared:structuredClone(value.snapshot.markers),merged:[]};if(command==="get_projection_invalidation_revision")return 0;if(command==="set_change_prepared")return new Promise(resolve=>{finish=()=>{value.snapshot.markers=[{changeId:"change",marked:Boolean((args as {marked:boolean}).marked),revision:2}];resolve(value.snapshot.markers[0]);};});return 1;});
 await mount(<><PreparedCheckbox change={change} presentation="board"/><PreparedCheckbox change={change}/></>);
 await expect.poll(()=>container!.querySelectorAll<HTMLInputElement>('input[type="checkbox"]:not(:disabled)').length).toBe(2);
 const controls=[...container!.querySelectorAll<HTMLElement>(".prepared-control")];
 for(const control of controls){
  const box=control.querySelector<HTMLElement>(".prepared-control__box")!;
  const check=control.querySelector<HTMLElement>(".prepared-control__check")!;
  const label=control.querySelector<HTMLElement>(".prepared-control__label")!;
  expect(getComputedStyle(check).opacity).toBe("1");
  expect(getComputedStyle(check).borderRightColor).toBe(resolvedColor("var(--color-accent)"));
  expect(getComputedStyle(box).borderColor).toBe(resolvedColor("var(--color-accent)"));
  expect(getComputedStyle(box).overflow).toBe("visible");
  const boxRect=box.getBoundingClientRect(),checkRect=check.getBoundingClientRect(),labelRect=label.getBoundingClientRect();
  expect(checkRect.top).toBeLessThan(boxRect.top-1);
  expect(checkRect.top).toBeGreaterThanOrEqual(labelRect.top);
  expect(checkRect.right).toBeLessThanOrEqual(labelRect.right);
  expect(labelRect.width).toBeGreaterThanOrEqual(24);
  expect(labelRect.height).toBeGreaterThanOrEqual(24);
 }
 document.documentElement.setAttribute("data-theme","dark");
 await expect.poll(()=>getComputedStyle(controls[0]!.querySelector<HTMLElement>(".prepared-control__check")!).borderRightColor).toBe(resolvedColor("var(--color-accent)"));
 document.documentElement.removeAttribute("data-theme");
 await userEvent.tab();
 const focusedInput=document.activeElement as HTMLInputElement;
 expect(focusedInput.type).toBe("checkbox");
 expect(getComputedStyle(focusedInput.nextElementSibling!).outlineStyle).toBe("solid");
 expect(getComputedStyle(focusedInput.nextElementSibling!).outlineWidth).toBe("2px");
 await userEvent.keyboard(" ");
 await expect.poll(()=>controls[0]!.hasAttribute("data-busy")).toBe(true);
 const busyBox=controls[0]!.querySelector<HTMLElement>(".prepared-control__box")!;
 await expect.poll(()=>getComputedStyle(busyBox).opacity).toBe("0.5");
 expect(getComputedStyle(busyBox,"::after").animationName).toBe("prepared-control-progress");
 finish?.();
 await expect.poll(()=>controls[0]!.hasAttribute("data-busy")).toBe(false);
 await expect.poll(()=>getComputedStyle(controls[1]!.querySelector<HTMLElement>(".prepared-control__check")!).opacity).toBe("0");
});
test("Draft 卡片勾选框与按钮紧凑同行，中英文大字号与失败说明不拆行", async()=>{
 try {
 const projectId=crypto.randomUUID();const change={id:"change",projectId,revision:1,stage:"Draft" as const};const value=projection(projectId);
 let reject=false;
 mockIPC(command=>{if(command==="get_managed_card_markers")return {prepared:structuredClone(value.snapshot.markers),merged:[]};if(command==="get_projection_invalidation_revision")return 0;if(command==="set_change_prepared")return reject?Promise.reject(new Error("实际保存失败")):null;return 1;});
 const copies=[{locale:"zh-CN",remove:"删除",advance:"批准并运行"},{locale:"en-US",remove:"Delete",advance:"Approve & Run"}];
 const view=(copy:typeof copies[number])=> <div className="board-columns"><section className="board-column"><div className="board-column__cards">
   <article className="board-card-shell">
     <div className="board-card__actions board-card__actions--draft">
       <PreparedCheckbox change={change} presentation="board"/>
       <ActionGroup secondary={<ActionButton purpose="remove">{copy.remove}</ActionButton>} primary={<ActionButton purpose="advance">{copy.advance}</ActionButton>} />
     </div>
   </article>
 </div></section></div>;
 const remount=async (copy:typeof copies[number])=>{{await cleanupReact();container=undefined;}await mount(view(copy));};
 const assertRow=async(copy:typeof copies[number])=>{
  const actions=container!.querySelector<HTMLElement>(".board-card__actions--draft")!;
  const card=container!.querySelector<HTMLElement>(".board-card-shell")!.getBoundingClientRect();
  const box=container!.querySelector<HTMLElement>(".prepared-control__box")!.getBoundingClientRect();
  const label=container!.querySelector<HTMLElement>(".prepared-control__label")!.getBoundingClientRect();
  const buttonElements=[...container!.querySelectorAll<HTMLButtonElement>(".board-card__actions--draft .action-group button")];
  const buttons=buttonElements.map(button=>button.getBoundingClientRect());
  const groupElement=container!.querySelector<HTMLElement>(".board-card__actions--draft .action-group")!;
  const group=groupElement.getBoundingClientRect();
  const bounds=actions.getBoundingClientRect();
  expect(card.width).toBeGreaterThanOrEqual(240);
  expect(buttonElements.map(button=>button.textContent)).toEqual([copy.remove,copy.advance]);
  expect(Math.abs((box.top+box.height/2)-(group.top+group.height/2))).toBeLessThanOrEqual(1);
  expect(label.right).toBeLessThanOrEqual(group.left);
  expect(buttons[0]!.right).toBeLessThanOrEqual(buttons[1]!.left);
  for(const rect of [label,group,...buttons]){expect(rect.left).toBeGreaterThanOrEqual(bounds.left-1);expect(rect.right).toBeLessThanOrEqual(bounds.right+1);expect(rect.top).toBeGreaterThanOrEqual(bounds.top-1);expect(rect.bottom).toBeLessThanOrEqual(bounds.bottom+1);}
  expect(actions.scrollWidth).toBeLessThanOrEqual(actions.clientWidth+1);
  expect(groupElement.scrollWidth).toBeLessThanOrEqual(groupElement.clientWidth+1);
 };
 for(const copy of copies){
  await remount(copy);
  await expect.poll(()=>container!.querySelector<HTMLInputElement>('input[type="checkbox"]')!.disabled).toBe(false);
  document.documentElement.style.removeProperty("--appearance-ui-size");
  await assertRow(copy);
  for(const size of ["20px","24px"]){document.documentElement.style.setProperty("--appearance-ui-size",size);await expect.poll(()=>getComputedStyle(document.documentElement).getPropertyValue("--appearance-ui-size").trim()).toBe(size);await assertRow(copy);}
 }
 document.documentElement.style.removeProperty("--appearance-ui-size");
 const lastCopy=copies[copies.length-1]!;
 reject=true;container!.querySelector<HTMLInputElement>('input[type="checkbox"]')!.click();
 await expect.poll(()=>container!.querySelector(".prepared-control__error")?.textContent).toContain("实际保存失败");
 const actions=container!.querySelector<HTMLElement>(".board-card__actions--draft")!;
 const error=container!.querySelector<HTMLElement>(".prepared-control__error")!.getBoundingClientRect();
 const box=container!.querySelector<HTMLElement>(".prepared-control__box")!.getBoundingClientRect();
 const group=container!.querySelector<HTMLElement>(".board-card__actions--draft .action-group")!.getBoundingClientRect();
 const buttonElements=[...container!.querySelectorAll<HTMLButtonElement>(".board-card__actions--draft .action-group button")];
 expect(buttonElements.map(button=>button.textContent)).toEqual([lastCopy.remove,lastCopy.advance]);
 expect(Math.abs((box.top+box.height/2)-(group.top+group.height/2))).toBeLessThanOrEqual(1);
 expect(error.top).toBeGreaterThanOrEqual(group.bottom-1);
 expect(error.width).toBeCloseTo(actions.clientWidth,0);
 expect(actions.scrollWidth).toBeLessThanOrEqual(actions.clientWidth+1);
 } finally {
  document.documentElement.style.removeProperty("--appearance-ui-size");
 }
});
function resolvedColor(value:string){const probe=document.createElement("span");probe.style.color=value;document.body.append(probe);const color=getComputedStyle(probe).color;probe.remove();return color;}
test("页面读取不启动托管，play 直接提交且不显示确认面，pause 回读实际状态",async()=>{
 const projectId=crypto.randomUUID();const value=projection(projectId);const operations:string[]=[];
 mockIPC((command,args)=>{if(command==="get_orchestration")return structuredClone(value);if(command==="get_projection_invalidation_revision")return 0;if(command==="control_orchestration"){const operation=(args as {operation:string}).operation;operations.push(operation);value.paused=operation!=="play";return null;}return 1;});
 await mount(<OrchestrationControls projectId={projectId} onOpenChange={()=>{}}/>);
 await expect.poll(()=>container!.querySelector<HTMLButtonElement>('button[aria-label="开启或恢复本项目托管"]')!.disabled).toBe(false);expect(operations).toEqual([]);
 expect(container!.querySelector(".orchestration-control__waves")).toBeNull();
 container!.querySelector<HTMLButtonElement>('button[aria-label="开启或恢复本项目托管"]')!.click();
 await expect.poll(()=>operations).toEqual(["play"]);expect(document.querySelector("dialog")).toBeNull();
 await expect.poll(()=>container!.querySelector('.orchestration-control')!.getAttribute('data-running')).toBe("true");
 expect(container!.querySelector(".orchestration-control__waves")).not.toBeNull();
 container!.querySelector<HTMLButtonElement>('button[aria-label="暂停本项目托管"]')!.click();
 await expect.poll(()=>operations).toEqual(["play","pause"]);
 await expect.poll(()=>container!.querySelector('.orchestration-control')!.getAttribute('data-running')).toBe("false");
 expect(container!.querySelector(".orchestration-control__waves")).toBeNull();
 expect(container!.querySelector('details')).toBeNull();expect(container!.textContent).not.toContain("授权范围");
});
test("托管卡片按运行状态着色，暂停为中性灰，浅色和深色下图标、文字与焦点可读", async () => {
 const projectId=crypto.randomUUID();const value=projection(projectId);
 mockIPC((command,args)=>{if(command==="get_orchestration")return structuredClone(value);if(command==="get_projection_invalidation_revision")return 0;if(command==="control_orchestration"){value.paused=(args as {operation:string}).operation!=="play";return null;}return 1;});
 await mount(<OrchestrationControls projectId={projectId} onOpenChange={()=>{}}/>);
 const control=()=>container!.querySelector<HTMLElement>(".orchestration-control")!;
 const icon=()=>control().querySelector<SVGElement>(".orchestration-control__header > svg")!;
 const channels=(value:string)=>{const numbers=value.match(/[\d.]+/g)!.map(Number);const units=value.startsWith("color(")?numbers.slice(-3):numbers.slice(0,3).map(channel=>channel/255);return units.map(channel=>channel*255);};
 const channelGap=(left:string,right:string)=>{const a=channels(left),b=channels(right);return Math.max(...a.map((channel,index)=>Math.abs(channel-b[index]!)));};
 const luminance=(value:string)=>channels(value).map(channel=>{const normalized=channel/255;return normalized<=0.03928?normalized/12.92:((normalized+0.055)/1.055)**2.4;}).reduce((total,channel,index)=>total+channel*[0.2126,0.7152,0.0722][index]!,0);
 const contrast=(left:string,right:string)=>{const [high,low]=[luminance(left),luminance(right)].sort((a,b)=>b-a);return (high!+0.05)/(low!+0.05);};
 const tokens=()=>({sidebar:resolvedColor("var(--color-sidebar)"),accent:resolvedColor("var(--color-accent)"),ink:resolvedColor("var(--color-accent-contrast)"),text:resolvedColor("var(--color-text)"),icon:resolvedColor("var(--color-accent-readable)")});
 const focused=()=>getComputedStyle(document.activeElement!);
 const assertPaused=async () => {
  await expect.poll(()=>control().getAttribute("data-running")).toBe("false");
  const token=tokens(),surface=getComputedStyle(control()).backgroundColor;
  expect(channelGap(surface,token.sidebar)).toBeGreaterThanOrEqual(12);
  expect(Math.max(...channels(surface))-Math.min(...channels(surface))).toBeLessThanOrEqual(8);
  expect(channelGap(getComputedStyle(control()).color,token.text)).toBeLessThanOrEqual(1);
  expect(channelGap(getComputedStyle(icon()).color,token.icon)).toBeLessThanOrEqual(1);
  expect(container!.querySelector(".orchestration-control__waves")).toBeNull();
  expect(contrast(getComputedStyle(control()).color,surface)).toBeGreaterThanOrEqual(4.5);
  await expect.poll(()=>contrast(getComputedStyle(control().querySelector(".orchestration-control__actions svg")!).color,surface)).toBeGreaterThanOrEqual(3);
  return surface;
 };
 const assertRunning=async () => {
  await expect.poll(()=>control().getAttribute("data-running")).toBe("true");
  const token=tokens(),surface=getComputedStyle(control()).backgroundColor;
  expect(channelGap(surface,token.accent)).toBeLessThanOrEqual(1);
  expect(channelGap(getComputedStyle(control()).color,token.ink)).toBeLessThanOrEqual(1);
  expect(channelGap(getComputedStyle(icon()).color,token.ink)).toBeLessThanOrEqual(1);
  expect(contrast(getComputedStyle(control()).color,surface)).toBeGreaterThanOrEqual(4.5);
  await expect.poll(()=>contrast(getComputedStyle(control().querySelector(".orchestration-control__actions svg")!).color,surface)).toBeGreaterThanOrEqual(3);
  return surface;
 };
 const pausedSurface=await assertPaused();
 await userEvent.tab();
 expect(control().contains(document.activeElement)).toBe(true);
 expect(focused().outlineStyle).toBe("solid");
 expect(channelGap(focused().outlineColor,tokens().icon)).toBeLessThanOrEqual(1);
 expect(contrast(focused().outlineColor,pausedSurface)).toBeGreaterThanOrEqual(3);
 container!.querySelector<HTMLButtonElement>('button[aria-label="开启或恢复本项目托管"]')!.click();
 const runningSurface=await assertRunning();
 await userEvent.tab();
 expect(channelGap(focused().outlineColor,tokens().ink)).toBeLessThanOrEqual(1);
 expect(contrast(focused().outlineColor,runningSurface)).toBeGreaterThanOrEqual(3);
 document.documentElement.setAttribute("data-theme","dark");
 await expect.poll(()=>channelGap(getComputedStyle(control()).backgroundColor,resolvedColor("var(--color-accent)"))).toBeLessThanOrEqual(1);
 const darkRunningSurface=await assertRunning();
 await expect.poll(()=>channelGap(focused().outlineColor,tokens().ink)).toBeLessThanOrEqual(1);
 expect(contrast(focused().outlineColor,darkRunningSurface)).toBeGreaterThanOrEqual(3);
 container!.querySelector<HTMLButtonElement>('button[aria-label="暂停本项目托管"]')!.click();
 await assertPaused();
});
test("托管角标仅查询 Done 身份，提交事件直接更新对应卡片，点击才查验收",async()=>{
 const projectId=crypto.randomUUID();
 const calls: { command: string; args: unknown }[]=[];
 let finish: (value: { prepared: []; merged: [] }) => void = () => {};
 mockIPC((command,args)=>{
  if(command==="get_projection_invalidation_revision")return 0;
  calls.push({command,args});
  if(command==="get_managed_card_markers")return new Promise(resolve=>{finish=resolve;});
  if(command==="get_accept_operation_observation")return {};
  return 0;
 });
 await mount(<><ManagedMergedBadge change={{projectId,id:"ready",stage:"Ready"}}/><ManagedMergedBadge change={{projectId,id:"manual",stage:"Done"}}/><ManagedMergedBadge change={{projectId,id:"delegated",stage:"Done"}}/></>);
 await expect.poll(()=>calls).toEqual([{command:"get_managed_card_markers",args:{projectId,preparedIds:[],mergedIds:["manual","delegated"]}}]);
 const payload={projectId,kind:"merged",changeId:"delegated",commandId:"original-accept"};
 await emit("sdable-managed-card-marker", payload);
 finish({prepared:[],merged:[]});
 await expect.poll(()=>container!.querySelectorAll(".managed-merged").length).toBe(1);
 await emit("sdable-managed-card-marker", payload);
 expect(container!.querySelectorAll(".managed-corner-badge").length).toBe(1);
 expect(calls).toHaveLength(1);
 container!.querySelector<HTMLButtonElement>(".managed-merged")!.click();
 await expect.poll(()=>calls.filter(call=>call.command==="get_accept_operation_observation")).toEqual([{
  command:"get_accept_operation_observation",args:{projectId,changeId:"delegated",commandId:"original-accept",executionId:null},
 }]);
 expect(calls.filter(call=>call.command==="get_orchestration")).toEqual([]);
});

test("托管角标统一形态并让卡片标题避开角标", async () => {
  const projectId = crypto.randomUUID();
  const merged = [{ changeId: "done", commandId: "accept" }, { changeId: "done-en", commandId: "accept-en" }];
  mockIPC(command => command === "get_managed_card_markers" ? { prepared: [], merged } : 0);

  const card = (badge: React.ReactNode) => <article className="board-card-shell">
    <button type="button" className="board-card"><span className="board-card__title">
      A long title that must yield to the managed corner badge
    </span></button>
    {badge}
  </article>;
  await mount(<div style={{ width: 240 }}>
    {card(<ManagedMergedBadge change={{ projectId, id: "done", stage: "Done" }} />)}
    {card(<ManagedMergedBadge change={{ projectId, id: "done-en", stage: "Done" }} locale="en-US" />)}
    {card(<ManagedQueueBadge locale="zh-CN" />)}
    {card(<ManagedQueueBadge locale="en-US" />)}
  </div>);

  const readBadges = () => [...container!.querySelectorAll<HTMLElement>(".managed-corner-badge")];
  await expect.poll(() => readBadges().map(badge => badge.textContent)).toEqual(["托管", "Managed", "托管", "Managed"]);
  const titleWidths = readBadges().map(badge => {
    const style = getComputedStyle(badge);
    const badgeRect = badge.getBoundingClientRect();
    const cardRect = badge.parentElement!.getBoundingClientRect();
    const title = badge.parentElement!.querySelector<HTMLElement>(".board-card__title")!;
    const titleRect = title.getBoundingClientRect();
    expect(style.paddingLeft).toBe(style.paddingRight);
    expect(parseFloat(style.borderTopRightRadius)).toBeGreaterThan(0);
    expect(style.borderTopRightRadius).toBe(style.borderBottomLeftRadius);
    expect(badgeRect.right).toBeCloseTo(cardRect.right - badge.parentElement!.clientLeft, 0);
    expect(badgeRect.top).toBeCloseTo(cardRect.top + badge.parentElement!.clientTop, 0);
    expect(titleRect.top).toBeLessThan(badgeRect.bottom);
    expect(titleRect.right).toBeLessThan(badgeRect.left);
    expect(title.scrollWidth).toBeGreaterThan(title.clientWidth);
    expect(getComputedStyle(title).textOverflow).toBe("ellipsis");
    return titleRect.width;
  });
  expect(titleWidths[0]).toBeGreaterThan(titleWidths[1]!);
  expect(titleWidths[2]).toBe(titleWidths[0]);
  expect(titleWidths[3]).toBe(titleWidths[1]);
});

test("待处理链接读取失败保留任务并显示原读取错误", async()=>{
 const projectId=crypto.randomUUID();const value=projection(projectId);
 value.snapshot.tasks=[{id:"task",changeId:"pending-change",group:"blocked",waitingReason:"humanDecision",operation:null,lastOperation:null,handedOver:false,settledReason:null,temporary:false,acceptanceWait:null,humanStart:null}];
 value.titles={"pending-change":{title:"原任务标题",error:null,stage:"Running",canRetryAcceptance:false,humanStartPaused:false}};
 mockIPC(command=>command==="get_orchestration"?structuredClone(value):command==="list_orchestration_adoption_candidates"?[]:0);
 await mount(<OrchestrationControls projectId={projectId} onOpenChange={async()=>{throw new Error("原 Change 读取失败");}}/>);
 await openManagement();
 await expect.poll(()=>document.querySelector("dialog")!.textContent).toContain("原任务标题");
 [...document.querySelectorAll<HTMLButtonElement>("dialog button")].find(b=>b.textContent==="原任务标题")!.click();
 await expect.poll(()=>document.querySelector("dialog")!.textContent).toContain("原 Change 读取失败");
 expect(document.querySelector("dialog")!.textContent).toContain("原任务标题");
 expect(document.querySelector("dialog")!.textContent).not.toContain("重试验收");
});

async function openManagement() {
 await expect.poll(()=>container!.querySelector<HTMLButtonElement>('button[aria-label="编辑托管模式"]')).not.toBeNull();
 const trigger=container!.querySelector<HTMLButtonElement>('button[aria-label="编辑托管模式"]')!;
 trigger.focus();trigger.click();await expect.poll(()=>document.querySelector("dialog")?.open).toBe(true);
 await expect.poll(()=>input("工作名额").disabled).toBe(false);
}
function button(label:string) {return [...document.querySelectorAll<HTMLButtonElement>("dialog button")].find(b=>b.textContent===label || b.getAttribute("aria-label")===label)!;}
function input(label: string) {
  return page.getByRole("spinbutton", { name: label, exact: true }).element() as HTMLInputElement;
}
function fill(element:HTMLInputElement,value:string) {
 Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,"value")!.set!.call(element,value);
 element.dispatchEvent(new Event("input",{bubbles:true}));
}
test("容量按设置行展示，改回或取消收起操作，确认后回读", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  const saved: { workLimit: number; blockedLimit: number }[] = [];
  mockIPC((command, args) => {
    if (command === "get_orchestration") return structuredClone(value);
    if (command === "control_orchestration") {
      const { workLimit, blockedLimit } = args as { workLimit: number; blockedLimit: number };
      saved.push({ workLimit, blockedLimit });
      Object.assign(value.snapshot.configuration, { workLimit, blockedLimit });
      return null;
    }
    return command === "list_orchestration_adoption_candidates" ? [] : 0;
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  const work = input("工作名额");
  const blocked = input("阻塞名额");
  const actions = () => page.getByRole("button", { name: /^(保存容量|取消修改)$/ }).elements();
  expect(actions()).toHaveLength(0);
  expect(work.getBoundingClientRect().bottom).toBeLessThanOrEqual(blocked.getBoundingClientRect().top);
  for (const field of [work, blocked]) {
    expect(field.labels![0]!.getBoundingClientRect().right).toBeLessThan(field.getBoundingClientRect().left);
  }
  fill(work, "3");
  await expect.poll(() => actions().length).toBe(2);
  const heading = page.getByRole("heading", { name: "容量", exact: true }).element().getBoundingClientRect();
  const cancel = button("取消修改").getBoundingClientRect();
  expect(cancel.left).toBeGreaterThan(heading.right);
  expect(cancel.top).toBeLessThan(heading.bottom);
  expect(cancel.bottom).toBeGreaterThan(heading.top);
  fill(work, "2");
  await expect.poll(() => actions().length).toBe(0);
  fill(work, "4");
  fill(blocked, "0");
  button("取消修改").click();
  await expect.poll(() => actions().length).toBe(0);
  expect([work.value, blocked.value]).toEqual(["2", "2"]);
  expect(saved).toHaveLength(0);
  fill(blocked, "0");
  button("保存容量").click();
  await expect.poll(() => actions().length).toBe(0);
  expect(saved).toEqual([{ workLimit: 2, blockedLimit: 0 }]);
  expect(blocked.value).toBe("0");
});
test("容量非法、低于占用及保存失败保留草稿；关闭返回焦点且不提交",async()=>{
 const projectId=crypto.randomUUID(),value=projection(projectId);let reject=true;let saves=0;
 value.snapshot.tasks=[{id:"task",changeId:"change",group:"work",waitingReason:null,operation:null,lastOperation:null,handedOver:false,settledReason:null,temporary:false,acceptanceWait:null,humanStart:null},{id:"blocked",changeId:"blocked",group:"blocked",waitingReason:"humanDecision",operation:null,lastOperation:null,handedOver:false,settledReason:null,temporary:false,acceptanceWait:null,humanStart:null}];
 value.titles={change:{title:"完整真实标题",error:null,stage:"Running",canRetryAcceptance:false,humanStartPaused:false}};
 mockIPC((command,args)=>{if(command==="get_orchestration")return structuredClone(value);if(command==="list_orchestration_adoption_candidates")return [];if(command==="control_orchestration"){saves++;if(reject)throw new Error("容量保存失败");Object.assign(value.snapshot.configuration,{workLimit:(args as {workLimit:number}).workLimit});return null;}return 0;});
 await mount(<OrchestrationControls projectId={projectId} onOpenChange={()=>{}}/>);await expect.poll(()=>container!.textContent).toContain("工作 1/2");await openManagement();
 fill(input("工作名额"),"0");await expect.poll(()=>input("工作名额").value).toBe("0");button("保存容量").click();await expect.poll(()=>document.querySelector("dialog")!.textContent).toContain("正整数");expect(saves).toBe(0);
 fill(input("工作名额"),"3");fill(input("阻塞名额"),"0");button("保存容量").click();await expect.poll(()=>document.querySelector("dialog")!.textContent).toContain("容量不能低于当前占用");expect(saves).toBe(0);
 fill(input("阻塞名额"),"2");button("保存容量").click();await expect.poll(()=>saves).toBe(1);await expect.poll(()=>button("保存容量").disabled).toBe(false);expect(input("工作名额").value).toBe("3");expect(document.querySelector("dialog .error-projection__detail-body")!.textContent).toContain("容量保存失败");
 reject=false;button("保存容量").click();await expect.poll(()=>container!.textContent).toContain("工作 1/3");expect(input("工作名额").value).toBe("3");
 fill(input("工作名额"),"4");document.querySelector<HTMLButtonElement>('button[aria-label="关闭托管管理"]')!.click();await expect.poll(()=>document.querySelector("dialog")).toBeNull();expect(saves).toBe(2);expect(document.activeElement?.getAttribute("aria-label")).toBe("编辑托管模式");
 await openManagement();expect(input("工作名额").value).toBe("3");
});
test("托管订阅首次失败后可以恢复并读取任务",async()=>{
 const projectId=crypto.randomUUID(),value=projection(projectId);
 const reads:boolean[]=[];
 mockIPC((command,args)=>{
  if(command==="list_orchestration_adoption_candidates")return [];
  if(command!=="get_orchestration")return 0;
  reads.push((args as {summaryOnly:boolean}).summaryOnly);
  return structuredClone(value);
 });
 const { __TAURI_INTERNALS__: tauri } = window as unknown as {
   __TAURI_INTERNALS__: { invoke: typeof invoke };
 };
 const send = tauri.invoke;
 let rejectFirst = true;
 vi.spyOn(tauri, "invoke").mockImplementation(async (command, args, options) => {
   if (rejectFirst && command === "plugin:event|listen" && (args as { event?: string })?.event === "sdable-orchestration-updated") {
     rejectFirst = false;
     throw new Error("无法订阅托管状态");
   }
   return send(command, args, options);
 });
 await mount(<OrchestrationControls projectId={projectId} onOpenChange={()=>{}}/>);
 await expect.poll(()=>container!.textContent).toContain("无法订阅托管状态");
 expect(reads).toEqual([]);
 [...container!.querySelectorAll<HTMLButtonElement>("button")].find(item=>item.textContent==="查看与恢复")!.click();
 await expect.poll(()=>document.querySelector("dialog")?.textContent).toContain("暂无托管任务");
 expect(reads).toEqual([false]);
});

test("当前队列读取失败可就地重试，成功后收起重试入口", async () => {
  const projectId = crypto.randomUUID(), value = projection(projectId);
  let fail = true;
  mockIPC((command, args) => {
    if (command !== "get_orchestration") return 0;
    if (fail && !(args as { summaryOnly: boolean }).summaryOnly) throw new Error("任务列表读取失败");
    return structuredClone(value);
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await page.getByRole("button", { name: "编辑托管模式" }).click();
  const dialog = document.querySelector("dialog")!;
  await expect.poll(() => dialog.textContent).toContain("任务列表读取失败");
  expect(dialog.textContent).not.toContain("暂无托管任务");
  fail = false;
  button("重试读取").click();
  await expect.poll(() => dialog.textContent).toContain("暂无托管任务");
  expect(button("重试读取")).toBeUndefined();
});
test("标题失败保留任务，刷新回读真实标题及原验收处理入口",async()=>{
 const projectId=crypto.randomUUID(),value=projection(projectId);
 value.snapshot.tasks=[{id:"task",changeId:"outside-board",group:"blocked",waitingReason:"humanDecision",operation:null,lastOperation:null,handedOver:false,settledReason:null,temporary:false,acceptanceWait:null,humanStart:null}];
 value.titles={"outside-board":{title:null,error:"实际标题读取失败",stage:"Ready",canRetryAcceptance:false,humanStartPaused:false}};
 const modes: boolean[] = [];
 const opened: string[] = [];
 let controlCalls = 0;
 mockIPC((command,args)=>{
  if (command === "control_orchestration") controlCalls++;
  if(command==="list_orchestration_adoption_candidates")return [];
  if(command!=="get_orchestration")return 0;
  const summaryOnly=(args as {summaryOnly:boolean}).summaryOnly;
  modes.push(summaryOnly);
  if(!summaryOnly)return structuredClone(value);
  const {configuration,tasks,backpressure,humanStartCount}=value.snapshot;
  return {snapshot:{configuration,tasks:tasks.map(({changeId,group,handedOver})=>({changeId,group,handedOver})),backpressure,humanStartCount},paused:value.paused,failure:value.failure};
 });
 await mount(<OrchestrationControls projectId={projectId} onOpenChange={id=>{opened.push(id);}}/>);await expect.poll(()=>container!.textContent).toContain("阻塞 1/2");
 expect(modes).toEqual([true]);
 await openManagement();
 expect(modes).toEqual([true,false]);
 expect(document.querySelector("dialog")!.textContent).toContain("标题读取失败");expect(document.querySelector("dialog")!.textContent).not.toContain("outside-board");
 value.titles["outside-board"]={title:"跨分页任务的新标题",error:null,stage:"Ready",canRetryAcceptance:true,humanStartPaused:false};button("重试读取标题").click();
 await expect.poll(()=>document.querySelector("dialog")!.textContent).toContain("跨分页任务的新标题");expect(button("处理验收")).toBeDefined();
 button("处理验收").click();
 expect(opened).toEqual(["outside-board"]);
 expect(controlCalls).toBe(0);
});

test.each([
 ["Done", "humanDecision", "等待人工决定"], ["Cancelled", "humanDecision", "等待人工决定"],
 ["Done", "humanPaused", "WorkRound 已暂停"], ["Cancelled", "humanPaused", "WorkRound 已暂停"],
])("临时名额按超额和暂停显示，结束后保留当前原因，终态退出队列：%s/%s",async(stage, waitingReason, reasonLabel)=>{
 const projectId=crypto.randomUUID(),value=projection(projectId);
 value.snapshot.humanStartCount=1;
 value.snapshot.tasks=[{id:"task",changeId:"change",group:"blocked",waitingReason,operation:null,lastOperation:null,handedOver:false,settledReason:null,temporary:false,acceptanceWait:null,humanStart:{id:"human-play",kind:"humanStart",state:"accepted",source:{kind:"human",commandId:"human-play",startedAtMs:1,reason:"blockedChangePlay"},result:null}}];
 value.titles={change:{title:"真实任务",error:null,stage:"Running",canRetryAcceptance:false,humanStartPaused:false}};
 mockIPC(command=>command==="get_orchestration"?structuredClone(value):command==="list_orchestration_adoption_candidates"?[]:0);
 await mount(<OrchestrationControls projectId={projectId} onOpenChange={()=>{}}/>);
 await expect.poll(()=>container!.textContent).toContain("0/2 +1人工启动");
 await openManagement();
 const status = () => document.querySelector(".orchestration-task__status")?.textContent;
 expect(status()).toBe(reasonLabel);
 expect(container!.querySelector('[aria-label="阻塞 1/2"]')).not.toBeNull();
 value.snapshot.tasks.push(...["other-1", "other-2"].map(id => ({
   ...value.snapshot.tasks[0]!, id, changeId: id, group: "work" as const, waitingReason: null, humanStart: null,
 })));
 await emit("sdable-orchestration-updated", projectId);
 await expect.poll(status).toBe(`${reasonLabel} · 人工启动（临时名额）`);
 value.titles.change!.humanStartPaused = true;
 await emit("sdable-orchestration-updated", projectId);
 await expect.poll(status).toBe(`${reasonLabel} · 人工启动（暂停待继续）`);
 value.snapshot.humanStartCount = 0;
 value.snapshot.tasks[0]!.humanStart = null;
 value.titles.change!.stage = "Ready";
 await emit("sdable-orchestration-updated", projectId);
 await expect.poll(status).toBe(reasonLabel);
 expect(container!.querySelector(".orchestration-control__counts")!.textContent).not.toContain("人工启动");
 value.snapshot.tasks[0]!.settledReason = stage.toLowerCase();
 value.titles.change!.stage = stage;
 await emit("sdable-orchestration-updated", projectId);
 await expect.poll(() => button("真实任务")).toBeUndefined();
 expect(document.querySelectorAll(".orchestration-task")).toHaveLength(2);
 expect(container!.querySelector('.orchestration-control__counts [aria-label="阻塞 0/2"]')).not.toBeNull();
});

test("减少动态效果时可查看任务并通过 Escape 返回焦点",async()=>{
 const reducedMotion=matchMedia("(prefers-reduced-motion: reduce)").matches;
 try {
 const projectId=crypto.randomUUID(),value=projection(projectId);
 value.paused=false;
 value.snapshot.tasks=Array.from({length:18},(_,i)=>({id:`task-${i}`,changeId:`change-${i}`,group:"work" as const,waitingReason:null,operation:null,lastOperation:null,handedOver:false,settledReason:null,temporary:false,acceptanceWait:null,humanStart:null}));
 value.snapshot.tasks[0]!.waitingReason="humanDecision";
 value.titles=Object.fromEntries(value.snapshot.tasks.map(task=>[task.changeId,{title:"很长的真实任务标题".repeat(8),error:null,stage:"Running",canRetryAcceptance:false,humanStartPaused:false}]));
 mockIPC(command=>command==="get_orchestration"?structuredClone(value):command==="list_orchestration_adoption_candidates"?[]:0);
 await mount(<OrchestrationControls projectId={projectId} onOpenChange={()=>{}}/>);
 await expect.poll(()=>container!.querySelector('.orchestration-control')!.getAttribute('data-running')).toBe("true");
 const waves=container!.querySelector<HTMLElement>('.orchestration-control__waves')!;
 expect(getComputedStyle(waves,"::before").animationName).toBe(matchMedia('(prefers-reduced-motion: reduce)').matches?"none":"orchestration-wave");
 await cdp().send("Emulation.setEmulatedMedia",{features:[{name:"prefers-reduced-motion",value:"reduce"}]});
 await expect.poll(()=>matchMedia("(prefers-reduced-motion: reduce)").matches).toBe(true);
 expect(getComputedStyle(waves,"::before").animationName).toBe("none");
 expect(getComputedStyle(waves,"::after").animationName).toBe("none");
 await cdp().send("Emulation.setEmulatedMedia",{features:[{name:"prefers-reduced-motion",value:"no-preference"}]});
 await expect.poll(()=>matchMedia("(prefers-reduced-motion: reduce)").matches).toBe(false);
 for (const [layer, seconds] of [["::before", 7], ["::after", 10]] as const) {
   const style = getComputedStyle(waves, layer);
   expect(style.animationName).toBe("orchestration-wave");
   expect(Math.abs(Number.parseFloat(style.animationDuration) - seconds)).toBeLessThan(1);
 }
 await openManagement();
 expect(document.querySelector(".orchestration-task__status")!.textContent).toBe("等待人工决定");
 document.documentElement.setAttribute("data-theme","dark");document.documentElement.style.setProperty("--appearance-ui-size","20px");
 expect(document.querySelectorAll('.orchestration-task').length).toBe(18);
 value.paused=true;value.failure="真实托管驱动失败";await emit("sdable-orchestration-updated", projectId);await expect.poll(()=>container!.querySelector('.orchestration-control')!.getAttribute('data-running')).toBe("false");expect(container!.querySelector(".orchestration-control__waves")).toBeNull();
 await userEvent.keyboard("{Escape}");await expect.poll(()=>document.querySelector('dialog')).toBeNull();expect(document.activeElement?.getAttribute('aria-label')).toBe("编辑托管模式");
 } finally {
   await cdp().send("Emulation.setEmulatedMedia",{features:[{name:"prefers-reduced-motion",value:reducedMotion?"reduce":"no-preference"}]});
 }
});


test("人工恢复后事件回读清除当前等待，旧失败仅保留历史且空闲不重复读取", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  value.snapshot.tasks = [{ id: "task", changeId: "change", group: "blocked", waitingReason: "operationFailed", operation: null, lastOperation: "start", handedOver: false, settledReason: null, temporary: false, acceptanceWait: null, humanStart: null }];
  value.snapshot.requests = [{ id: "start", kind: "start", state: "failed", result: { message: "原启动失败" } }];
  value.titles = { change: { title: "待恢复任务", error: null, stage: "Draft", canRetryAcceptance: false, humanStartPaused: false } };
  value.snapshot.tasks[0]!.acceptanceWait = acceptPreflightFixture({ projectId, changeId: "change", revision: 1, eligible: false, operation: "accept" });
  let reads = 0;
  mockIPC(command => {
    if (command === "get_orchestration") { reads++; return structuredClone(value); }
    return command === "list_orchestration_adoption_candidates" ? [] : 0;
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("需要在 Change 中处理或恢复");
  value.snapshot.tasks[0]!.operation = "current";
  value.snapshot.requests.push({ id: "current", kind: "accept", state: "accepted", result: null });
  await emit("sdable-orchestration-updated", projectId);
  expect(document.querySelector(".orchestration-task__status")?.textContent).toBe("需要在 Change 中处理或恢复");
  value.snapshot.tasks[0]!.waitingReason = null;
  await emit("sdable-orchestration-updated", projectId);
  await expect.poll(() => document.querySelector(".orchestration-task__status")?.textContent).toBe("验收中");
  value.snapshot.tasks[0]!.operation = null;
  value.snapshot.tasks[0]!.group = "work";
  value.titles.change!.stage = "Ready";
  await emit("sdable-orchestration-updated", projectId);
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("Ready");
  expect(document.querySelector("dialog")!.textContent).not.toContain("需要在 Change 中处理或恢复");
  const dialog = document.querySelector("dialog")!;
  const details = button("详情");
  expect(details.getAttribute("aria-expanded")).toBe("false");
  expect(dialog.textContent).not.toContain("原启动失败");
  expect(dialog.textContent).not.toContain("上次验收资格观察");
  details.click();
  await expect.poll(() => dialog.textContent).toContain("原启动失败");
  expect(dialog.textContent).toContain("上次托管操作（历史）");
  expect(dialog.textContent).toContain("上次验收资格观察");
  details.click();
  await expect.poll(() => dialog.textContent).not.toContain("原启动失败");
  expect(dialog.querySelector(".orchestration-task__status")?.textContent).toBe("Ready");
  const settledReads = reads;
  await vi.advanceTimersByTimeAsync(100);
  expect(reads).toBe(settledReads);
});


test("读取期间连续通知合并回读，旧响应不覆盖新事实", async () => {
  const projectId = crypto.randomUUID();
  const value = projection(projectId);
  let pending: ((value: Fixture) => void) | undefined;
  let delay = false;
  let reads = 0;
  mockIPC(command => {
    if (command === "get_orchestration") {
      reads++;
      if (delay) { delay = false; return new Promise<Fixture>(resolve => { pending = resolve; }); }
      return structuredClone(value);
    }
    return command === "list_orchestration_adoption_candidates" ? [] : 0;
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await openManagement();
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("暂无托管任务");
  const initialReads = reads;
  delay = true;
  await emit("sdable-orchestration-updated", projectId);
  await expect.poll(() => pending != null).toBe(true);
  const old = structuredClone(value);
  value.snapshot.tasks = [{ id: "task", changeId: "change", group: "work", waitingReason: null, operation: null, lastOperation: null, handedOver: false, settledReason: null, temporary: false, acceptanceWait: null, humanStart: null }];
  value.titles = { change: { title: "最新提交", error: null, stage: "Ready", canRetryAcceptance: true, humanStartPaused: false } };
  for (let index = 0; index < 3; index++) {
    await emit("sdable-orchestration-updated", projectId);
  }
  pending!(old);
  await expect.poll(() => document.querySelector("dialog")!.textContent).toContain("最新提交");
  expect(reads).toBe(initialReads + 2);
});


test("managed capacity failure and retry use the English interface", async () => {
 const projectId = crypto.randomUUID();
 const value = projection(projectId);
 let saves = 0;
 applicationStore.setState({ locale: "en-US" });
 try {
  mockIPC((command, args) => {
   if (command === "get_orchestration") return structuredClone(value);
   if (command === "list_orchestration_adoption_candidates") return [];
   if (command === "control_orchestration") {
    saves++;
    if (saves === 1) throw new Error("容量保存失败");
    value.snapshot.configuration.workLimit = (args as { workLimit: number }).workLimit;
    return null;
   }
   return 0;
  });
  await mount(<OrchestrationControls projectId={projectId} onOpenChange={() => {}} />);
  await expect.poll(() => container!.textContent).toContain("Work 0/2");
  await page.getByRole("button", { name: "Edit managed mode" }).click();
  await expect.poll(() => input("Work slots").disabled).toBe(false);
  fill(input("Work slots"), "3");
  await page.getByRole("button", { name: "Save capacity" }).click();
  await expect.poll(() => document.querySelector("dialog .error-projection__summary")?.textContent).toBe("Could not complete the managed operation or load its status");
  expect(input("Work slots").value).toBe("3");
  await page.getByRole("button", { name: "Save capacity" }).click();
  await expect.poll(() => container!.textContent).toContain("Work 0/3");
  await expect.poll(() => document.querySelector("dialog .error-projection__summary")).toBeNull();
  expect(saves).toBe(2);
 } finally {
  applicationStore.setState({ locale: "zh-CN" });
 }
});
