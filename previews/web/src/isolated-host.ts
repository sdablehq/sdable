import { isAbsolute } from 'node:path';
import type { RunAuthorization } from '@sdable/service-runtime/dispatcher';
import { isolatedAdapter } from './isolated-adapter.ts';
import type { OfflineProject } from './isolated-project.ts';
import { isolatedService } from './isolated-service.ts';
import { windowsRootless } from './windows-rootless.ts';

// Only the provisioned Host supplies these paths. Neither the project nor
// the serialized Bundle request can select an engine or a recovery ledger.
export function isolatedHost(distribution: string, ledger: string, helperPath: string) {
  if (!isAbsolute(ledger) || !isAbsolute(helperPath)) throw new Error('Missing Host isolation paths');
  const service = isolatedService(windowsRootless(distribution), ledger, helperPath);
  return {
    bind(project: OfflineProject, authorization: RunAuthorization) {
      return isolatedAdapter(service, project, authorization, helperPath);
    },
    recoverAfterExit: service.recoverAfterExit,
  };
}
