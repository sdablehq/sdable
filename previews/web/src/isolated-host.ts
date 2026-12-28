import { randomUUID } from 'node:crypto';
import { lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, renameSync } from 'node:fs';
import { isAbsolute, join, relative, resolve, sep } from 'node:path';
import { publishBytes } from '@sdable/node-operations/publication';
import type { RunAuthorization } from '@sdable/service-runtime/dispatcher';
import { withRunOperation } from '@sdable/service-runtime/operation';
import { observeResource, stopResource } from '@sdable/service-runtime/process-group';
import { runComponent, runIdentity } from '@sdable/service-runtime/run-path';
import { isolatedAdapter, readIsolatedGeneration } from './isolated-adapter.ts';
import type { OfflineProject } from './isolated-project.ts';
import { isolatedService } from './isolated-service.ts';
import { assertWindowsProvision, windowsRootless } from './windows-rootless.ts';

interface Provision {
  distribution: string;
  runtimeRoot: string;
  resourceHostPath: string;
  helperPath: string;
}

const marker = 'isolation-owner.json';

function contains(root: string, path: string) {
  const rel = relative(root, path);
  return !isAbsolute(rel) && rel !== '..' && !rel.startsWith('..' + sep);
}

// The trusted parent supplies executable paths. A journal can identify a
// generation, never an executable, a mount, a distribution or a sibling run.
export function isolatedHost({ distribution, runtimeRoot, resourceHostPath, helperPath }: Provision) {
  assertWindowsProvision(distribution);
  if (![runtimeRoot, resourceHostPath, helperPath].every(path => isAbsolute(path) && path === resolve(path)))
    throw new Error('Missing Host isolation paths');
  const attempts = join(runtimeRoot, 'attempts');
  const operation = { runtimeRoot, helperPath };
  const ticketPath = (run: string) => join(run, 'resource-owner.json');
  function check(auth: RunAuthorization) {
    const { runId, runDirectory, resourceContext, workspace } = auth;
    const name = runComponent(runId);
    if (runIdentity(name) !== runId || auth.runtimeRoot !== runtimeRoot ||
        runDirectory !== join(attempts, name) || !isAbsolute(workspace) ||
        realpathSync(runDirectory) !== runDirectory || realpathSync(workspace) !== workspace ||
        contains(attempts, workspace) || contains(workspace, attempts) ||
        resourceContext.resourceHostPath !== resourceHostPath ||
        resourceContext.resourceTicket.recordPath !== ticketPath(runDirectory))
      throw new Error('Invalid isolated Host scope');
    return resourceContext.resourceTicket.generation;
  }
  function read(run: string, runId: string) {
    const path = join(run, marker);
    const meta = lstatSync(path);
    if (!meta.isFile() || meta.nlink !== 1 || meta.size > 8192) throw new Error('Invalid isolation owner');
    const saved = JSON.parse(readFileSync(path, 'utf8'));
    if (saved.version !== 1 || saved.runId !== runId || saved.distribution !== distribution ||
        typeof saved.workspace !== 'string' || !isAbsolute(saved.workspace) ||
        typeof saved.generation !== 'string' || !saved.generation.trim() ||
        typeof saved.id !== 'string' || !/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(saved.id))
      throw new Error('Mismatched isolation owner');
    const directory = join(run, 'isolated-' + saved.id);
    const ledger = join(directory, 'ledger');
    if (!lstatSync(directory).isDirectory() || !lstatSync(ledger).isDirectory())
      throw new Error('Redirected isolation ledger');
    return { generation: saved.generation as string, workspace: saved.workspace as string, directory, ledger };
  }
  return {
    // Publish before launching a worker. No container can be created without
    // the marker. A later generation cannot overwrite an unresolved owner.
    async prepare(auth: RunAuthorization) {
      const generation = check(auth);
      const run = auth.runDirectory;
      await withRunOperation(run, () => {
        const view = observeResource(auth.resourceContext);
        if (view.phase !== 'prepared' || view.members.length || view.generation !== generation)
          throw new Error('Unprepared isolation owner');
        if (lstatSync(join(run, marker), { throwIfNoEntry: false }))
          throw new Error('Previous isolation owner needs recovery');
        const id = randomUUID();
        const directory = join(run, 'isolated-' + id);
        mkdirSync(directory);
        mkdirSync(join(directory, 'ledger'));
        publishBytes(join(run, marker), JSON.stringify({
          version: 1, distribution, id, generation, runId: auth.runId, workspace: auth.workspace,
        }), { mode: 'createNew' });
      }, operation);
    },
    bind(project: OfflineProject, auth: RunAuthorization) {
      const generation = check(auth);
      const owner = read(auth.runDirectory, auth.runId);
      if (generation !== owner.generation || owner.workspace !== auth.workspace || project.root !== owner.workspace)
        throw new Error('Stale isolation owner');
      const view = observeResource(auth.resourceContext);
      if (view.phase !== 'spawned' || view.generation !== generation ||
          !view.members.some(member => member.pid === process.pid)) throw new Error('Inactive isolation worker');
      const service = isolatedService(windowsRootless(distribution), owner.ledger, helperPath);
      return isolatedAdapter(service, project, auth, helperPath, owner.directory);
    },
    // Startup and orderly shutdown use the same scan. Reconstruct the ticket
    // only under the trusted root. Never stop a live owner to enable recovery.
    async recoverAfterExit() {
      const recovered: string[] = [];
      const failures: unknown[] = [];
      if (!lstatSync(runtimeRoot).isDirectory() || realpathSync(runtimeRoot) !== runtimeRoot) throw new Error('Invalid isolation runtime');
      const parent = lstatSync(attempts, { throwIfNoEntry: false });
      if (!parent) return recovered;
      if (!parent.isDirectory()) throw new Error('Invalid isolation attempts');
      for (const entry of readdirSync(attempts, { withFileTypes: true })) {
        const runId = runIdentity(entry.name);
        if (!runId) continue;
        try {
          if (!entry.isDirectory()) throw new Error('Invalid isolation run');
          const run = join(attempts, entry.name);
          const path = join(run, marker);
          if (!lstatSync(path, { throwIfNoEntry: false })) continue;
          await withRunOperation(run, async () => {
            if (!lstatSync(path, { throwIfNoEntry: false })) return;
            const owner = read(run, runId);
            const resourceTicket = { recordPath: ticketPath(run), generation: owner.generation };
            const context = { resourceHostPath, resourceTicket };
            const verify = () => {
              const view = observeResource(context);
              if (view.generation !== owner.generation || view.phase !== 'stopped' || view.members.length !== 0)
                throw new Error('Isolation owner has not stopped');
            };
            // A crashed controller may have left a spent Job marked spawned.
            // Only a prepared generation can be launched. Never signal members.
            const previous = observeResource(context);
            if (previous.generation === owner.generation && previous.phase === 'spawned' &&
                previous.members.length === 0 && !stopResource(context, false))
              throw new Error('Failed to settle exited isolation owner');
            verify();
            const published = () => readIsolatedGeneration(owner.directory, owner.generation, owner.workspace, runId);
            const expected = published();
            const service = isolatedService(windowsRootless(distribution), owner.ledger, helperPath);
            const ids = await service.recoverAfterExit();
            if (expected !== published() || (expected !== null && !ids.includes(expected)))
              throw new Error('Published isolation generation was not recovered');
            verify();
            const current = read(run, runId);
            if (current.directory !== owner.directory || current.generation !== owner.generation || current.workspace !== owner.workspace)
              throw new Error('Isolation owner replaced during recovery');
            renameSync(path, join(owner.directory, 'settled.json'));
            recovered.push(...ids);
          }, operation);
        } catch (error) {
          failures.push(error);
        }
      }
      if (failures.length) throw new AggregateError(failures, 'Unresolved isolation owners');
      return recovered;
    },
  };
}
