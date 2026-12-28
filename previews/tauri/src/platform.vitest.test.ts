import { afterEach, expect, test, vi } from 'vitest';
import { template } from '@sdable/service-runtime/configuration';
import { execute } from './service-entry.ts';
import { execute as provider } from './provider.ts';
import { previewInstanceDirectory, previewObservationSource, previewObservationSources } from './observation-source.ts';
import { mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

afterEach(() => vi.unstubAllEnvs());

test('both Tauri entries report the same launch prerequisites', async () => {
  const config = template('tauri');
  const request = { protocolVersion: 1, bundleId: 'tauri', configuration: config, action:'probe' };
  const probe = async () => {
    const result = await execute(request);
    const direct = await provider('probe', {runtimeRoot:tmpdir(), instanceKey:'a::b',resourceContext:{resourceHostPath:'',resourceTicket:{recordPath:'',generation:''}}});
    expect(result).toEqual({ready:direct.ready,error:direct.error});
    return result;
  };
  await probe();
  if (process.platform === 'win32') {
    vi.stubEnv('ProgramFiles', undefined);
    vi.stubEnv('ProgramW6432', undefined);
    expect(await probe()).toEqual({ready:false, error:expect.stringContaining('Git Bash')});
  }
});

test('enumeration preserves the logical instance and ignores invalid directories', () => {
  const runtimeRoot=mkdtempSync(join(tmpdir(),'sdable-observations-'));
  try {
    const instance = {runtimeRoot,instanceKey:'Attempt:中文~::Service'};
    mkdirSync(previewInstanceDirectory(instance),{recursive:true});
    mkdirSync(join(runtimeRoot,'attempts','unrelated'));
    expect(previewObservationSources(runtimeRoot)).toEqual([previewObservationSource(instance)]);
  } finally { rmSync(runtimeRoot,{recursive:true,force:true}); }
});
