import { test } from 'vitest';
import assert from 'node:assert/strict';
import { parseEnvironment } from '@sdable/service-runtime/environment';
import { template, environment, validate } from '@sdable/service-runtime/configuration';
import { execute } from '@sdable/service-runtime/dispatcher';
import type { BundleRequest } from '@sdable/service-runtime/dispatcher';
import type { ServiceConfig } from '@sdable/service-runtime/configuration';
import { configurationDescriptor } from '@sdable/service-runtime/configuration-schema';
import { stageWebService } from '../../../../previews/web/scripts/composition.ts';
import { stagePreviewTauriRuntime } from '../../../../previews/tauri/scripts/stage-preview-tauri.ts';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
type ConfigurationDescriptor = ReturnType<typeof configurationDescriptor>;

function isConfigurationDescriptor(value: unknown): value is ConfigurationDescriptor {
 return value !== null && typeof value === 'object' &&
  'schemaVersion' in value && value.schemaVersion === 1 &&
  'schema' in value && value.schema !== null && typeof value.schema === 'object' &&
  'translations' in value && value.translations !== null && typeof value.translations === 'object';
}
test('dotenv preserves quoted hashes, equals, empty values, comments and export',()=>{
 const text='# comment\nexport URL=https://host/?a=b\nEMPTY=\nTEXT="hello # world" # note\nSINGLE=\'some value\'\nPLAIN=value # note';
 assert.deepEqual(parseEnvironment(text),{URL:'https://host/?a=b',EMPTY:'',TEXT:'hello # world',SINGLE:'some value',PLAIN:'value'});
 assert.deepEqual(environment({...template('web'),environment:text},[]),parseEnvironment(text));
});
test('invalid and retired JSON configurations fail without execution or fallback',()=>{
 const invalid: unknown[] = [{KEY:'value'},'broken','BAD-KEY=value','KEY=1\nKEY=2','KEY="unclosed'];
 for(const text of invalid)assert.throws(()=>parseEnvironment(text));
 assert.throws(()=>Reflect.apply(validate,null,[{...template('web'),environment:{}}]),/environment/);
 assert.equal(parseEnvironment('COMMAND=$(touch never)').COMMAND,'$(touch never)');
});
test('dependency references require declared and ready services',async()=>{
 const configuration={...template('web'),environment:'API=${services.api.url}\nPORT=${services.api.port}'};
 await assert.rejects(()=>execute({protocolVersion:1,bundleId:'web',action:'validate',configuration,dependencyIds:[]}),/not declared/);
 assert.throws(()=>environment(configuration,[]),/not ready/);
 assert.deepEqual(environment(configuration,[{serviceId:'api',state:'ready',endpoint:'http://localhost:4000'}]),{API:'http://localhost:4000',PORT:'4000'});
});
test('Bundle schema describes both web templates and Tauri without executable editor content',async()=>{
 const descriptorCases: Array<[bundleId: string, kinds: string[]]> = [['web',['backend','web']],['tauri',['tauri']]];
 for(const [bundleId,kinds] of descriptorCases) {
  const descriptor=await execute({protocolVersion:1,bundleId,action:'schema'});
  assert.deepEqual(descriptor,configurationDescriptor(bundleId));
  assert.ok(isConfigurationDescriptor(descriptor));
  assert.equal(descriptor.schemaVersion,1);
  assert.equal(descriptor.schema.$schema,'http://json-schema.org/draft-07/schema#');
  assert.deepEqual(descriptor.schema.properties.kind.enum,kinds);
  if(bundleId==='tauri') {
   assert.equal(descriptor.schema.properties.port,undefined);
   assert.equal(descriptor.schema.properties.readiness,undefined);
   assert.equal(descriptor.schema.properties.execution.properties.imageReference,undefined);
   assert.equal(descriptor.schema.properties.execution.properties.workspaceTarget,undefined);
  }
  const zh = descriptor.translations['zh-CN'];
  const en = descriptor.translations['en-US'];
  assert.ok(zh && en);
  assert.equal(zh['service.start.label'],'启动命令');
  assert.equal(en['service.start.label'],'Start command');
  assert.match(zh['service.start.description'] ?? '',/启动此服务/);
  assert.equal(JSON.stringify(descriptor).includes('<script'),false);
 }
 await assert.rejects(()=>execute({protocolVersion:1,bundleId:'web',action:'editor'}),/Unsupported Service Bundle action editor/);
 await assert.rejects(()=>execute({protocolVersion:1,bundleId:'web',action:'template',kind:'tauri'}),/does not belong/);
});
test('schema constraints and Bundle domain rules reject invalid input on the same save path',async()=>{
 const web=template('web');
 for(const bad of [
  {...web,workingDirectory:'   '},
  {...web,start:'   '},
  {...web,port:65536},
  {...web,timeoutSeconds:4},
  {...web,readiness:{kind:'http'}},
  {...web,execution:{kind:'appleContainer',imageReference:'  ',workspaceTarget:'/workspace'}},
 ] satisfies ServiceConfig[]) assert.throws(()=>validate(bad));
 assert.throws(()=>validate({...web,workingDirectory:'../escape'}),/workspace/);
 assert.throws(()=>validate({...web,environment:'BAD-KEY=value'}),/KEY=VALUE/);
 assert.deepEqual(await execute({protocolVersion:1,bundleId:'web',action:'validate',configuration:web,dependencyIds:[]}),{presentation:'embeddedWeb',timeoutSeconds:120});
});
test('staged web and Tauri Bundle entry validates outside the development checkout',async()=>{
 const root=resolve('.');
 const isolated=mkdtempSync(join(tmpdir(),'sdable-schema-stage-'));
 try {
  const cases: Array<[bundleId: string, kind: ServiceConfig['kind']]> = [['web','backend'],['tauri','tauri']];
  for(const [bundleId,kind] of cases) {
   const stageRoot=join(isolated,bundleId);
   if (bundleId === 'web') await stageWebService(stageRoot, { sourceRoot: root });
   else await stagePreviewTauriRuntime(stageRoot, { sourceRoot: root });
   const target=join(stageRoot,'service-bundle');
   for(const action of ['schema','validate']) {
    const request: BundleRequest={protocolVersion:1,bundleId,action,configuration:template(kind),dependencyIds:[]};
    const result=spawnSync(process.execPath,[join(target,'entry.mjs')],{cwd:isolated,input:JSON.stringify(request),encoding:'utf8'});
    assert.equal(result.status,0,result.stderr);
    const envelope=JSON.parse(result.stdout);
    assert.equal(envelope.protocolVersion,1);
    if(action==='schema')assert.equal(envelope.result.schemaVersion,1);
    else assert.equal(envelope.result.timeoutSeconds,kind==='tauri'?240:120);
   }
  }
 } finally { rmSync(isolated,{recursive:true,force:true}); }
});
