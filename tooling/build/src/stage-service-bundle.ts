import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { StorageCompatibilityManifest } from './storage-compatibility.ts';
import { stageModuleClosure, type ModuleClosureOptions, type ModuleEntry } from './stage-module-closure.ts';

export async function stageServiceBundle(options: Omit<ModuleClosureOptions, 'entries'> & {
  id: 'web' | 'tauri'; entry: string; additionalEntries?: ModuleEntry[];
}): Promise<string[]> {
  const { id, repositoryRoot, destination, entry, additionalEntries = [], ...composition } = options;
  const serviceSource = join(repositoryRoot, 'packages/service-runtime/src');
  const entries: ModuleEntry[] = [
    { source: entry, destination: 'service-bundle/entry.mjs' },
    { source: join(serviceSource, 'runtime-log.ts'), destination: 'service-bundle/runtime-log.mjs' },
    ...additionalEntries,
  ];
  const inputs = await stageModuleClosure({ repositoryRoot, destination, entries, ...composition });
  const serviceDirectory = join(destination, 'service-bundle');
  await writeFile(join(serviceDirectory, 'protocol.json'), JSON.stringify({ protocolVersion: 1, resourceProtocolVersion: 1 }) + '\n');
  const observation: { observationStorageManifest(id: 'web' | 'tauri'): StorageCompatibilityManifest } =
    await import(pathToFileURL(join(serviceDirectory, 'observation.mjs')).href);
  await writeFile(join(serviceDirectory, 'storage-compatibility.json'),
    JSON.stringify(observation.observationStorageManifest(id), null, 2) + '\n');
  return inputs;
}
