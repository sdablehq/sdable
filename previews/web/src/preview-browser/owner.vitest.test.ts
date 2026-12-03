import assert from 'node:assert/strict';
import { test } from 'vitest';
import { PreviewBrowserOwner } from './owner.ts';

test('actual browser tool preserves a failed MCP result instead of flattening its attachments', async () => {
  const original = {isError:true,structuredContent:{errorId:'upstream-id',detail:'execution failed'},_meta:{trace:'upstream'},content:[
    {type:'text',text:'upstream execution failed',annotations:{audience:['assistant']}},
    {type:'image',mimeType:'image/png',data:'AQID'},
    {type:'resource',resource:{uri:'test:failure',text:'original detail'}},
  ]};
  const owner: PreviewBrowserOwner = Reflect.construct(PreviewBrowserOwner,[{}, {pages:()=>[{}]},'http://localhost','/tmp',()=>{}]);
  Object.assign(owner,{allowed:new Set(['browser_take_screenshot']),connection:{client:{callTool:async()=>original}}});
  Object.defineProperty(owner,'refresh',{value:async()=>{}});
  const result = await owner.tool('browser_take_screenshot',{filename:'missing-image.png'});
  assert.deepEqual(result,original,'A failed screenshot must not read an absent output file or discard its result');
});

test('a malformed upstream browser protocol response remains an exception', async () => {
  const owner: PreviewBrowserOwner = Reflect.construct(PreviewBrowserOwner,[{}, {pages:()=>[{}]},'http://localhost','/tmp',()=>{}]);
  Object.assign(owner,{allowed:new Set(['browser_snapshot']),connection:{client:{callTool:async()=>({content:[{type:'image',data:'AQID'}]})}}});
  Object.defineProperty(owner,'refresh',{value:async()=>{}});
  await assert.rejects(owner.tool('browser_snapshot',{}),error=>error instanceof Error && 'previewTransportFailed' in error);
});
