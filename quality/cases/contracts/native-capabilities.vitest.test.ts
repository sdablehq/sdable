import assert from 'node:assert/strict';
import { test } from 'vitest';
import {readFileSync} from 'node:fs';
import {nativeTool,sameNativeScope} from '../../../previews/tauri/src/cua-native.ts';
import type {RawCuaCall} from '../../../previews/tauri/src/cua-native.ts';
interface NativeToolCatalogEntry { name: string }
const catalog: NativeToolCatalogEntry[]=JSON.parse(readFileSync(new URL('../../../packages/preview-contracts/src/native-tools.json',import.meta.url),'utf8'));
const names=catalog.map(tool=>tool.name);

test('native calls preserve upstream arguments and all result fields without extra snapshots or replay',async()=>{
  const args={pid:42,window_id:7,element_token:'exact-token',button:'right',action:'show_menu',count:2,delivery_mode:'foreground'};
  const result={content:[{type:'image',data:'abc',mimeType:'image/png',annotations:{audience:['assistant']}}],structuredContent:{effect:'unverifiable'},isError:false,_meta:{trace:'a'}};
  let calls=0;
  const call: RawCuaCall={raw:async(name,received)=>{calls++;assert.equal(name,'click');assert.strictEqual(received,args);return result;}};
  assert.strictEqual(await nativeTool({name:'click',arguments:args},{pid:42},call,names),result);
  assert.equal(calls,1);
  result.isError=true;
  assert.strictEqual(await nativeTool({name:'click',arguments:args},{pid:42},call,names),result);
  assert.equal(calls,2);
});
test('foreign target and tools outside the native authority never reach Cua',async()=>{
  const call: RawCuaCall={raw:()=>{throw new Error('must not dispatch');}};
  for(const name of ['kill_app','launch_app','get_desktop_state','clipboard_read','browser_click','set_config','replay_trajectory']) {
    await assert.rejects(nativeTool({name,arguments:{pid:42}},{pid:42},call,names),/outside.*manifest/);
  }
  for(const pid of [null,43,'42',0]) {
    await assert.rejects(nativeTool({name:'click',arguments:{pid}},{pid:42},call,names),/outside.*process/);
  }
});
test('transport failure is surfaced once and never retried',async()=>{
  let calls=0;
  await assert.rejects(nativeTool({name:'type_text',arguments:{pid:42,text:'once'}},{pid:42},
    {raw:()=>{calls++;throw new Error('connection lost');}},names),/connection lost/);
  assert.equal(calls,1);
});
test('generation comparison survives JSON key reordering and rejects PID reuse',()=>{
 const scope={pid:42,startedAt:'one',supervisorPid:40,supervisorStartedAt:'parent',executablePath:'/tmp/app'};
 assert.ok(sameNativeScope(scope,Object.fromEntries(Object.entries(scope).reverse())));
 assert.ok(!sameNativeScope(scope,{...scope,startedAt:'two'}));
 assert.ok(!sameNativeScope(scope,{...scope,executablePath:'/tmp/foreign'}));
 assert.ok(!sameNativeScope(scope,{}));
});

test('connection-derived PID is injected only when absent and original fields remain intact',async()=>{
 const arguments_={window_id:7,element_token:'token',button:'middle'};
 const call: RawCuaCall={raw:async(name,args)=>{assert.equal(name,'click');assert.deepEqual(args,{...arguments_,pid:42});return {content:[]};}};
 await nativeTool({name:'click',arguments:arguments_},{pid:42},call,names);
 assert.ok(!Object.hasOwn(arguments_,'pid'));
});
