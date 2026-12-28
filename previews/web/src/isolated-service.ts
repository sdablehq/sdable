import { randomUUID } from 'node:crypto';
import { lstatSync, mkdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import {
  isolatedInstance,
  isolatedNodeImage,
  type IsolationPlan,
  type LocalEngine,
} from './isolated-instance.ts';
import { isolatedRun, recoverIsolatedRuns } from './isolated-run.ts';
import { stageOfflineProject, type OfflineProject } from './isolated-project.ts';

// No project code can execute until the Host has published a bound receipt.
// Without a release the watchdog exits and Docker removes the container.
const bootstrap = [
  'set -eu',
  'for i in $(seq 1 150); do test ! -f /data/released || break; sleep .1; done',
  'test -f /data/released || exit 74',
  'cd /data',
  'cp -r /project/. .',
  'export HOME=/data PORT=8080 HOST=127.0.0.1',
  'npm ci --offline --ignore-scripts --no-audit --no-fund --no-bin-links',
  // PID 1 forwards TERM to this supervisor. The verified namespace ends
  // when it exits, including descendants which ignored graceful shutdown.
  'node . & child=$!',
  'trap \'kill -TERM "$child" 2>/dev/null || :; sleep 1; exit 0\' TERM',
  // Keep headroom for the namespace-verified stop. If the project
  // exhausts the cgroup, this supervisor can exit without another exec.
  'while kill -0 "$child" 2>/dev/null; do read -r used < /sys/fs/cgroup/pids.current || exit 76; test "$used" -lt 30 || exit 76; sleep .5 || exit 76; done',
  'wait "$child"',
].join('; ');

interface ProvisionedEngine {
  engine: LocalEngine;
  source(directory: string): string;
}

// Each ledger is owned by one Host resource generation. Only the Host can
// select its directory and backend. Never share it with a project or browser.
export function isolatedService(backend: ProvisionedEngine, ledger: string, helperPath: string) {
  const { engine, source } = backend;
  const directory = (generation: string) => {
    if (!/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(generation))
      throw new Error('Invalid service generation');
    const path = join(ledger, 'instance-' + generation);
    if (!lstatSync(ledger).isDirectory() || !lstatSync(path).isDirectory())
      throw new Error('Invalid service state');
    return path;
  };
  function planFor(path: string, generation: string): IsolationPlan {
    const project = join(path, 'project');
    if (!lstatSync(project).isDirectory()) throw new Error('Invalid service snapshot');
    return { generation, source: source(project), image: isolatedNodeImage, profile: 'offline-node' };
  }
  function open(generation: string) {
    const path = directory(generation);
    return isolatedRun(engine, path, planFor(path, generation), helperPath);
  }
  return {
    async start(project: OfflineProject) {
      const generation = randomUUID();
      if (!lstatSync(ledger).isDirectory()) throw new Error('Invalid service ledger');
      const path = join(ledger, 'instance-' + generation);
      const staging = join(ledger, 'staging-' + generation);
      mkdirSync(staging);
      let run;
      try {
        stageOfflineProject(project, join(staging, 'project'));
        const plan: IsolationPlan = {
          generation, source: source(join(path, 'project')), image: isolatedNodeImage, profile: 'offline-node',
        };
        run = isolatedRun(engine, path, plan, helperPath, staging);
      } catch (error) {
        rmSync(staging, { recursive: true, force: true });
        throw error;
      }
      try {
        const receipt = await run.start(['/bin/busybox', 'sh', '-c', bootstrap]);
        const target = isolatedInstance(engine, planFor(path, generation), receipt);
        target.verify();
        engine([
          'exec',
          receipt.id,
          '/bin/busybox',
          'sh',
          '-c',
          'test "$(/bin/busybox readlink /proc/self/ns/pid)" = "$1" || exit 73; set -C; : > /data/released',
          'sdable-release',
          receipt.namespace!,
        ]);
        engine([
          'exec',
          receipt.id,
          '/bin/busybox',
          'sh',
          '-c',
          'for i in $(seq 1 80); do nc -z -w 1 127.0.0.1 8080 && exit 0; sleep .1; done; exit 75',
        ]);
        target.verify();
        if (!/^HTTP\/1\.[01] 2\d\d /.test(target.probe().toString('latin1', 0, 16)))
          throw new Error('Isolated HTTP readiness failed');
        return generation;
      } catch (failure) {
        if (lstatSync(staging, { throwIfNoEntry: false })) {
          rmSync(staging, { recursive: true, force: true });
          throw failure;
        }
        try {
          await run.recover();
        } catch (cleanup) {
          throw new AggregateError(
            [failure, cleanup],
            'Service launch failed. Preserved recovery records at ' + path,
          );
        }
        throw failure;
      }
    },
    async query(generation: string) {
      const target = await open(generation).query();
      if (target && !/^HTTP\/1\.[01] 2\d\d /.test(target.instance.probe().toString('latin1', 0, 16))) {
        throw new Error('Isolated HTTP readiness failed');
      }
      return target;
    },
    async stop(generation: string) {
      await open(generation).recover();
    },
    recoverAfterExit() {
      return recoverIsolatedRuns(engine, ledger, source, helperPath);
    },
  };
}
