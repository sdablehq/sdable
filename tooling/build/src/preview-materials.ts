import { checkCuaMaterials, excludeEmbeddedComponents } from "./component-materials.ts";
import { join } from 'node:path';
import { buildOutputFiles, writeBuildFileIfChanged } from './build-cache.ts';

export async function writePreviewMaterials(stage: string, id: 'web' | 'tauri', entry: string, target = process.platform + "-" + process.arch): Promise<void> {
  const requiredFiles = (await buildOutputFiles(stage)).filter(path => path !== 'bundle-materials.json');
  if (!requiredFiles.includes(entry)) throw new Error('Preview materials omit their declared entry');
  if (id === "web") excludeEmbeddedComponents(requiredFiles);
  if (id === "tauri") checkCuaMaterials(requiredFiles, target);
  await writeBuildFileIfChanged(join(stage, 'bundle-materials.json'),
    `${JSON.stringify({ schemaVersion: 1, id, entry, requiredFiles }, null, 2)}\n`);
}
