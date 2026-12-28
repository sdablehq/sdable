import { lstatSync, readFileSync, readdirSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';
import { publishBytes } from '@sdable/node-operations/publication';
import { withWriterLease } from '@sdable/node-operations/writer-lease';
import {
  bindInstance, currentEngine, isolatedInstance, isolationOptions,
  type IsolationPlan, type IsolationReceipt, type LocalEngine,
} from './isolated-instance.ts';

// The Host supplies a private, per-generation run directory outside the mount.
// A partial start is evidence for reconciliation, never authority to adopt a
// container by label. Only a bound receipt can authorize destructive cleanup.
export function isolatedRun(engine: LocalEngine, directory: string, intended: IsolationPlan, helperPath?: string) {
  const plan = Object.freeze({ ...intended });
  const options = isolationOptions(plan);
  if (!isAbsolute(directory) || !lstatSync(directory).isDirectory()) throw new Error('Invalid isolation run directory');
  const path = (phase: string) => join(directory, 'isolation-' + phase + '.json');
  const save = (phase: string, data: unknown) => publishBytes(path(phase),JSON.stringify(data),{mode:'createNew'});
  const read = (phase: string) => {
    const metadata = lstatSync(path(phase));
    if (!metadata.isFile() || metadata.size > 65536) throw new Error('Invalid isolation record');
    return JSON.parse(readFileSync(path(phase),'utf8'));
  };
  function locked<T>(body: () => T) {
    return withWriterLease(path('intent'),body,helperPath ? {helperPath} : {});
  }
  return {
    start(command: readonly string[]) {
      return locked(() => {
        const owner = currentEngine(engine);
        save('intent',{plan,engine:owner});
        const id = engine(['create', ...options, ...command]).toString().trim();
        if (!/^[a-f0-9]{64}$/.test(id)) throw new Error('Unconfirmed isolated container creation');
        save('created',{id,engine:owner,generation:plan.generation});
        if (currentEngine(engine)!==owner || engine(['start',id]).toString().trim()!==id) {
          throw new Error('Unconfirmed isolated container start');
        }
        const receipt = bindInstance(engine,plan,owner,id);
        try {
          save('bound',receipt);
          return receipt;
        } catch (failure) {
          try { isolatedInstance(engine,plan,receipt).remove(); }
          catch (rollback) { throw new AggregateError([failure,rollback],'Isolated run publication and rollback failed'); }
          throw failure;
        }
      });
    },
    recover() {
      return locked(() => {
        const intent = read('intent');
        const created = read('created');
        const receipt: IsolationReceipt = read('bound');
        if (intent.plan.source !== plan.source || intent.plan.generation !== plan.generation || intent.plan.image !== plan.image
          || intent.engine !== created.engine || created.engine !== receipt.engine || created.id !== receipt.id
          || created.generation !== plan.generation || receipt.generation !== plan.generation
          || typeof receipt.id !== 'string' || !/^[a-f0-9]{64}$/.test(receipt.id) || currentEngine(engine)!==receipt.engine) {
          throw new Error('Mismatched isolation recovery records');
        }
        // Removal may have committed just before the Host stopped. Use an
        // exact, full-ID query to distinguish absence from an engine error.
        const present = () => {
          const value=engine(['ps','-aq','--no-trunc','--filter','id='+receipt.id]).toString().trim();
          if ((value && value!==receipt.id) || currentEngine(engine)!==receipt.engine) throw new Error('Unconfirmed isolation recovery');
          return !!value;
        };
        if (present()) {
          isolatedInstance(engine,plan,receipt).remove();
          if (present()) throw new Error('Container still present after removal');
        }
      });
    },
  };
}

// A trusted parent owns this directory outside the workspace and mounted
// project. Only scan it after the worker and all its Job members have exited.
// Never delete an incomplete journal or infer a target from Docker labels.
export async function recoverIsolatedRuns(engine: LocalEngine, directory:string,
  source:(project:string)=>string, helperPath?:string) {
  if (!isAbsolute(directory) || !lstatSync(directory).isDirectory()) throw new Error('Invalid recovery directory');
  const recovered:string[]=[];
  const failures:unknown[]=[];
  for (const entry of readdirSync(directory,{withFileTypes:true})) {
    try {
      if (!entry.isDirectory() || !/^instance-[0-9a-f-]{36}$/.test(entry.name)) throw new Error('Unexpected isolation entry');
      const run=join(directory,entry.name);
      const intent=join(run,'isolation-intent.json');
      const metadata=lstatSync(intent);
      if (!metadata.isFile() || metadata.size>65536) throw new Error('Invalid isolation intent');
      const {plan}=JSON.parse(readFileSync(intent,'utf8'));
      const project=join(run,'project');
      if (!lstatSync(project).isDirectory() || entry.name!=='instance-'+plan.generation ||
          plan.source!==source(project)) throw new Error('Mismatched isolation recovery scope');
      await isolatedRun(engine,run,plan,helperPath).recover();
      recovered.push(plan.generation);
    } catch(error) { failures.push(error); }
  }
  if (failures.length) throw new AggregateError(failures,'Preserved unresolved isolation records at '+directory);
  return recovered;
}
