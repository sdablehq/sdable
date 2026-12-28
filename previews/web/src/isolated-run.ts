import { randomUUID } from 'node:crypto';
import { lstatSync, readFileSync, readdirSync, renameSync } from 'node:fs';
import { setTimeout as delay } from 'node:timers/promises';
import { dirname, isAbsolute, join } from 'node:path';
import { publishBytes, syncParent } from '@sdable/node-operations/publication';
import { withWriterLease } from '@sdable/node-operations/writer-lease';
import {
  bindInstance,
  currentEngine,
  creationLabel,
  recoverCreation,
  discardUnstarted,
  isolatedInstance,
  isolationOptions,
  type IsolationPlan,
  type IsolationReceipt,
  type LocalEngine,
} from './isolated-instance.ts';

// The Host supplies a private, per-generation run directory outside the mount.
// A partial start is evidence for reconciliation, never authority to adopt a
// container by label. Only a bound receipt can authorize destructive cleanup.
export function isolatedRun(
  engine: LocalEngine,
  directory: string,
  intended: IsolationPlan,
  helperPath?: string,
  staging?: string,
) {
  const plan = Object.freeze({ ...intended });
  const options = isolationOptions(plan);
  if (staging && (!plan.profile || staging !== join(dirname(directory), 'staging-' + plan.generation) ||
      directory !== join(dirname(directory), 'instance-' + plan.generation)))
    throw new Error('Invalid isolation staging directory');
  if (!isAbsolute(directory) || !lstatSync(staging ?? directory).isDirectory())
    throw new Error('Invalid isolation run directory');
  const path = (phase: string) => join(directory, 'isolation-' + phase + '.json');
  const save = (phase: string, data: unknown) =>
    publishBytes(path(phase), JSON.stringify(data), { mode: 'createNew' });
  const read = (phase: string) => {
    const metadata = lstatSync(path(phase));
    if (!metadata.isFile() || metadata.nlink !== 1 || metadata.size > 65536) throw new Error('Invalid isolation record');
    return JSON.parse(readFileSync(path(phase), 'utf8'));
  };
  function locked<T>(body: () => T) {
    return withWriterLease(path('intent'), body, helperPath ? { helperPath } : {});
  }
  function records(recover = false) {
    const intent = read('intent');
    if (intent.plan.source !== plan.source || intent.plan.generation !== plan.generation ||
        intent.plan.profile !== plan.profile || intent.plan.image !== plan.image)
      throw new Error('Mismatched isolation recovery records');
    const cidPath = join(directory, 'engine.cid');
    let created;
    if (plan.profile && !lstatSync(path('created'), { throwIfNoEntry: false })) {
      const meta = lstatSync(cidPath, { throwIfNoEntry: false });
      if (meta && (!meta.isFile() || meta.nlink !== 1)) throw new Error('Invalid creation receipt');
      if (recover && intent.creation !== undefined && (!meta || meta.size === 0) &&
          !lstatSync(path('bound'), { throwIfNoEntry: false })) {
        created = recoverCreation(engine, plan, intent.engine, intent.creation);
        // Publish the recovered receipt before granting the ordinary
        // unstarted-only cleanup path authority. A failed write leaves evidence.
        save('created', created);
      } else {
        if (!meta || meta.size !== 64) throw new Error('Invalid creation receipt');
        created = { id: readFileSync(cidPath, 'utf8'), generation: plan.generation, engine: intent.engine };
      }
    } else created = read('created');
    if (
      intent.engine !== created.engine ||
      created.generation !== plan.generation ||
      typeof created.id !== 'string' ||
      !/^[a-f0-9]{64}$/.test(created.id) ||
      currentEngine(engine) !== created.engine
    )
      throw new Error('Mismatched isolation recovery records');
    const present = () => {
      const value = engine(['ps', '-aq', '--no-trunc', '--filter', 'id=' + created.id])
        .toString()
        .trim();
      if ((value && value !== created.id) || currentEngine(engine) !== created.engine)
        throw new Error('Unconfirmed isolation recovery');
      return !!value;
    };
    const bound = () => {
      const receipt: IsolationReceipt = read('bound');
      if (
        created.engine !== receipt.engine ||
        created.id !== receipt.id ||
        receipt.generation !== plan.generation
      )
        throw new Error('Mismatched isolation recovery records');
      return { receipt, instance: isolatedInstance(engine, plan, receipt) };
    };
    return { created, present, bound };
  }
  return {
    async start(command: readonly string[]) {
      const owner = currentEngine(engine);
      const creation = plan.profile ? randomUUID() : undefined;
      const intent = { plan, engine: owner, creation };
      if (staging) {
        // The ledger only exposes complete snapshots with a durable plan.
        // No engine mutation is permitted before this same-volume rename.
        const pending = join(staging, 'isolation-pending.json');
        await withWriterLease(pending, () => {
          publishBytes(pending, JSON.stringify(intent), { mode: 'createNew' });
        }, helperPath ? { helperPath } : {});
        renameSync(staging, directory);
      }
      return locked(() => {
        if (!staging) save('intent', intent);
        else {
          syncParent(directory);
          if (currentEngine(engine) !== owner || read('pending').creation !== creation)
            throw new Error('Isolation engine or intent changed before create');
        }
        const cid: string[] = [];
        if (plan.profile) {
          if (!plan.source.endsWith('/project')) throw new Error('Invalid service snapshot mount');
          cid.push('--label', creationLabel + '=' + creation, '--cidfile', plan.source.slice(0, -'project'.length) + 'engine.cid');
        }
        if (staging) {
          // From here on, even a lost CLI response needs engine evidence.
          renameSync(path('pending'), path('intent'));
          syncParent(path('intent'));
        }
        const id = engine(['create', ...cid, ...options, ...command])
          .toString()
          .trim();
        if (!/^[a-f0-9]{64}$/.test(id)) throw new Error('Unconfirmed isolated container creation');
        try {
          if (plan.profile && readFileSync(join(directory, 'engine.cid'), 'utf8') !== id)
            throw new Error('Inconsistent creation receipts');
          save('created', { id, engine: owner, generation: plan.generation });
        } catch (error) {
          if (plan.profile) discardUnstarted(engine, plan, id, owner);
          throw error;
        }
        if (currentEngine(engine) !== owner || engine(['start', id]).toString().trim() !== id) {
          throw new Error('Unconfirmed isolated container start');
        }
        const receipt = bindInstance(engine, plan, owner, id);
        try {
          save('bound', receipt);
          return receipt;
        } catch (failure) {
          try {
            isolatedInstance(engine, plan, receipt).remove();
          } catch (rollback) {
            throw new AggregateError([failure, rollback], 'Isolated run publication and rollback failed');
          }
          throw failure;
        }
      });
    },
    query() {
      return locked(() => {
        const { present, bound } = records();
        const target = bound();
        if (!present()) return null;
        target.instance.verify();
        return target;
      });
    },
    async recover() {
      const deadline = Date.now() + 20000;
      for (;;) {
        const settled = await locked(async () => {
          if (plan.profile && lstatSync(path('pending'), { throwIfNoEntry: false })) {
            const pending = read('pending');
            if (pending.plan.source !== plan.source || pending.plan.generation !== plan.generation ||
                pending.plan.profile !== plan.profile || pending.plan.image !== plan.image ||
                ['intent', 'created', 'bound'].some(phase => lstatSync(path(phase), { throwIfNoEntry: false })) ||
                lstatSync(join(directory, 'engine.cid'), { throwIfNoEntry: false }))
              throw new Error('Conflicting isolation creation state');
            return true;
          }
          const { created, present, bound } = records(true);
          if (plan.profile && !lstatSync(path('bound'), { throwIfNoEntry: false })) {
            if (!present()) return true;
            // An unbound bootstrap expires by itself. Do not grant a new
            // generation authority over an already started process.
            let state: string;
            try {
              state = engine(['container', 'inspect', '--format', '{{.State.Status}}', created.id])
                .toString()
                .trim();
            } catch (error) {
              // Auto-removal can complete between listing and inspecting.
              if (!present()) return true;
              throw error;
            }
            if (state !== 'created') return false;
            discardUnstarted(engine, plan, created.id, created.engine);
          } else {
            const target = bound();
            if (present()) {
              try {
                target.instance.remove();
              } catch (error) {
                // The watchdog can win the race between listing and removal.
                // A fresh absence check still requires the same engine and ID.
                if (!plan.profile) throw error;
                // During auto-removal the port/network state can disappear
                // before the ID. Observe only. Do not replay the signal.
                const until = Math.min(deadline, Date.now() + 5000);
                while (present()) {
                  if (Date.now() >= until) throw error;
                  await delay(150);
                }
                return true;
              }
            }
          }
          if (present()) throw new Error('Container still present after removal');
          return true;
        });
        if (settled) return;
        if (Date.now() > deadline) throw new Error('Unresolved bootstrap generation');
        await delay(400);
      }
    },
  };
}

// A trusted parent owns this directory outside the workspace and mounted
// project. Only scan it after the worker and all its Job members have exited.
// Never delete an incomplete journal or infer a target from Docker labels.
export async function recoverIsolatedRuns(
  engine: LocalEngine,
  directory: string,
  source: (project: string) => string,
  helperPath?: string,
) {
  if (!isAbsolute(directory) || !lstatSync(directory).isDirectory())
    throw new Error('Invalid recovery directory');
  const recovered: string[] = [];
  const failures: unknown[] = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    try {
      // An unpublished snapshot has never been used for Docker create.
      if (entry.isDirectory() && /^staging-[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/.test(entry.name)) continue;
      if (!entry.isDirectory() || !/^instance-[0-9a-f-]{36}$/.test(entry.name))
        throw new Error('Unexpected isolation entry');
      const run = join(directory, entry.name);
      const pending = join(run, 'isolation-pending.json');
      const intent = lstatSync(pending, { throwIfNoEntry: false }) ? pending : join(run, 'isolation-intent.json');
      const metadata = lstatSync(intent);
      if (!metadata.isFile() || metadata.nlink !== 1 || metadata.size > 65536) throw new Error('Invalid isolation intent');
      const { plan } = JSON.parse(readFileSync(intent, 'utf8'));
      const project = join(run, 'project');
      if (
        !lstatSync(project).isDirectory() ||
        entry.name !== 'instance-' + plan.generation ||
        plan.source !== source(project)
      )
        throw new Error('Mismatched isolation recovery scope');
      await isolatedRun(engine, run, plan, helperPath).recover();
      recovered.push(plan.generation);
    } catch (error) {
      failures.push(error);
    }
  }
  if (failures.length)
    throw new AggregateError(failures, 'Preserved unresolved isolation records at ' + directory);
  return recovered;
}
