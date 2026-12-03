import assert from 'node:assert/strict';
import { test } from 'vitest';
import { selectWindow, modalWindows, leafDialogFrames, windowElements, windowText, requireHealth } from '../../../previews/tauri/src/cua-computer.ts';
import { required } from '../../fixtures/assertions.ts';

test('Cua selection excludes foreign apps and menu layers and refuses ambiguous main/dialog windows', () => {
  const title='Sdable scoped main';
  const main={window_id:4,pid:42,title,layer:0};
  const windows=[{...main,window_id:1,layer:25},{...main,window_id:2,title:title+' auxiliary'},{...main,window_id:3,pid:99},main];
  assert.equal(selectWindow(windows,42,title,null,false).window_id,4);
  assert.throws(()=>selectWindow(windows.slice(0,3),42,title,null,false),/unique/);
  assert.throws(()=>selectWindow([...windows,main],42,title,null,false),/unique/);
  assert.equal(selectWindow(windows,42,title,null,false,[2]).window_id,2);
  assert.equal(selectWindow(windows,42,title,null,true,[2]).window_id,4);
  assert.throws(()=>selectWindow(windows,42,title,{windowId:4},false,[2]),/changed/);
  assert.throws(()=>selectWindow(windows,42,title,null,false,[2,4]),/Multiple/);
});
test('Cua health requires actual host identity and granted checks',()=>{
  const health={schema_version:'1',driver_version:'0.28.2',platform:'darwin',checks:['binary_version','platform_supported','session_active','bundle_identity','tcc_accessibility','tcc_screen_recording','ax_capability'].map(name=>({name,status:'pass',data:{bundle_identifier:'com.sdable.desktop'}}))};
  requireHealth(health);
  required(health.checks[4]).status='skip';assert.throws(()=>requireHealth(health),/tcc_accessibility/);required(health.checks[4]).status='pass';
  required(health.checks[3]).data.bundle_identifier='com.other';assert.throws(()=>requireHealth(health),/another host/);
});

test('attached dialog AX frame resolves its own CGWindowID and refuses ambiguity',()=>{
  const frame={x:100,y:80,w:500,h:300};
  const main={pid:42,layer:0,window_id:1,bounds:{x:50,y:50,width:600,height:500}};
  const sheet={pid:42,layer:0,window_id:2,bounds:{x:100,y:80,width:500,height:300}};
  assert.deepEqual(modalWindows([main,sheet,{...sheet,pid:99,window_id:3}],42,[frame]),[2]);
  assert.throws(()=>modalWindows([main],42,[frame]),/unique capture surface/);
  assert.throws(()=>modalWindows([main,sheet,{...sheet,window_id:4}],42,[frame]),/unique capture surface/);
});

test('Agent AX references exclude application and system menu trees outside the window',()=>{
  const elements = [
    {role:'AXWindow',depth:0,element_index:0},
    {role:'AXTextField',element_index:1,parent_index:0},
    {role:'AXMenuBar',depth:0,element_index:2},
    {role:'AXMenuItem',element_index:3,parent_index:2},
  ];
  assert.deepEqual(windowElements(elements),elements.slice(0,2));
  assert.deepEqual(windowElements(elements.slice(2)),[]);
});

test('nested dialogs select only the proven leaf while sibling dialogs remain ambiguous',()=>{
  const parent = {element_index:1, role:'AXSheet', frame:{x:0,y:0,w:800,h:500}};
  const child = {element_index:3, parent_index:2, role:'AXDialog', frame:{x:100,y:100,w:400,h:200}};
  const group = {element_index:2, parent_index:1, role:'AXGroup'};
  assert.deepEqual(leafDialogFrames([parent,group,child]),[child.frame]);
  assert.deepEqual(leafDialogFrames([parent,{...child,parent_index:0}]),[parent.frame,child.frame]);
  assert.deepEqual(leafDialogFrames([parent,group]),[parent.frame]);
  assert.throws(()=>leafDialogFrames([{...parent,parent_index:1}]),/Invalid native/);
  const {frame: _omittedFrame, ...childWithoutFrame} = child;
  assert.throws(()=>leafDialogFrames([childWithoutFrame]),/no capture frame/);
});


test('native observation preserves static window results while excluding application menus',()=>{
  const window='- [0] AXWindow "Fixture"\n  - AXStaticText = "Submitted: 中文"\n  - [1] AXButton "Submit"';
  assert.equal(windowText(window+'\n- [2] AXMenuBar\n  - [3] AXMenuItem "Other app"'),window);
  assert.equal(windowText('- [2] AXMenuBar\n  - [3] AXMenuItem "Other app"'),'');
});
