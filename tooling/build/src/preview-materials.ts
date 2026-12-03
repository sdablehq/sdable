import { join } from 'node:path';
import { buildOutputFiles, writeBuildFileIfChanged } from './build-cache.ts';

export async function writePreviewMaterials(stage: string, id: 'web' | 'tauri', entry: string): Promise<void> {
  const requiredFiles = (await buildOutputFiles(stage)).filter(path => path !== 'bundle-materials.json');
  if (!requiredFiles.includes(entry)) throw new Error('Preview materials omit their declared entry');
  await writeBuildFileIfChanged(join(stage, 'bundle-materials.json'),
    `${JSON.stringify({ schemaVersion: 1, id, entry, requiredFiles }, null, 2)}\n`);
}
