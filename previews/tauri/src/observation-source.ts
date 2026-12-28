import { runComponent, runIdentity } from '@sdable/service-runtime/run-path';
import { existsSync, readdirSync } from "node:fs";
import { join } from "node:path";

export interface PreviewInstance {
  runtimeRoot: string;
  instanceKey: string;
}

export interface PreviewObservationSource {
  readonly path: string;
  readonly instanceKey: string;
}

export function previewInstanceDirectory(instance: PreviewInstance): string {
  return join(instance.runtimeRoot, "attempts", runComponent(instance.instanceKey));
}

export function previewObservationSource(instance: PreviewInstance): PreviewObservationSource {
  return { path: join(previewInstanceDirectory(instance), "observation.json"), instanceKey: instance.instanceKey };
}

export function previewObservationSources(runtimeRoot: string): PreviewObservationSource[] {
  const attempts = join(runtimeRoot, "attempts");
  if (!existsSync(attempts)) return [];
  return readdirSync(attempts, { withFileTypes: true })
    .filter(entry => entry.isDirectory())
    .flatMap(entry => {
      const instanceKey = runIdentity(entry.name);
      return instanceKey === null ? [] : [previewObservationSource({ runtimeRoot, instanceKey })];
    });
}
