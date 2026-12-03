import { test } from 'vitest';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { executionScript, shellArguments, quote } from '@sdable/service-runtime/shell';
import { template, validate, environment } from '@sdable/service-runtime/configuration';
import type { ServiceConfig } from '@sdable/service-runtime/configuration';
for (const shell of ['/bin/zsh','/bin/bash']) {
  test(`${shell} preserves Setup exports, functions, tool selection and cd`,()=>{
    const root=mkdtempSync(join(tmpdir(),'service-shell-'));
    try {
      const result=spawnSync(shell,['-c',executionScript({directory:root,phaseFile:join(root,'phase'),setup:`export VALUE="it's ready"; nvm() { export SELECTED_NODE=project; }; nvm use; mkdir child; cd child`,start:`printf '%s|%s|%s' "$VALUE" "$SELECTED_NODE" "$PWD" > ${quote(join(root,'result'))}`})],{encoding:'utf8'});
      assert.equal(result.status,0,result.stderr);assert.equal(readFileSync(join(root,'result'),'utf8'),`it's ready|project|${root}/child`);
    }finally{rmSync(root,{recursive:true,force:true});}
  });
  test(`${shell} Setup failure prevents Start`,()=>{
    const root=mkdtempSync(join(tmpdir(),'service-shell-'));
    try {const result=spawnSync(shell,['-c',executionScript({directory:root,phaseFile:join(root,'phase'),setup:'/bin/sh -c \"exit 23\"',start:'touch started'})],{encoding:'utf8'});assert.equal(result.status,23);assert.equal(existsSync(join(root,'started')),false);assert.match(result.stderr,/SDABLE_SERVICE_SETUP_FAILED:23/);}finally{rmSync(root,{recursive:true,force:true});}
  });
}
test('Bundle templates validate and dependencies resolve at execution',()=>{
  const kinds: ServiceConfig['kind'][] = ['backend','web','tauri'];
  for(const kind of kinds)assert.doesNotThrow(()=>validate(template(kind)));
  const config=template('web');config.environment='BACKEND_URL=${services.api.url}';
  assert.throws(()=>environment(config,[]),/not ready/);
  assert.deepEqual(environment(config,[{serviceId:'api',state:'ready',endpoint:'http://127.0.0.1:3456'}]),{BACKEND_URL:'http://127.0.0.1:3456'});
  assert.deepEqual(shellArguments('/bin/zsh','command'),['-ilc','command']);assert.throws(()=>shellArguments('/bin/unknown','command'),/Unsupported/);
});
