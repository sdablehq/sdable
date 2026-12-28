// Candidate Linux-container policy. No platform discovery or service dispatch
// here. Only a trusted owner may supply the local engine and generation.
export interface IsolationPlan {
  readonly generation: string;
  readonly source: string;
  readonly profile?: 'offline-node';
  readonly image: string;
}
export interface IsolationReceipt {
  readonly engine: string;
  readonly id: string;
  readonly generation: string;
  readonly started: string;
  readonly namespace?: string;
}
export type LocalEngine = (args: string[], input?: Buffer) => Buffer;

// Offline npm preparation and the application share one bounded cgroup.
export const isolatedNodeImage='node@sha256:deb5d6677935319519001805859a80efb24b45a7e9e291f574809f3b938eba6f';

const label = 'com.sdable.preview.generation';
const scratch = 'rw,noexec,nosuid,nodev,size=8m';
const fullId = /^[0-9a-f]{64}$/;
const uuid = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/;

function requireMatch(condition: unknown): asserts condition {
  if (!condition) throw new Error('Isolated Web instance identity or policy mismatch');
}
function validPlan(plan: IsolationPlan) {
  requireMatch(plan.profile === undefined || (plan.profile === 'offline-node' && plan.image === isolatedNodeImage));
  requireMatch(typeof plan.generation === 'string' && uuid.test(plan.generation)
    && typeof plan.image === 'string' && /^[a-z0-9][a-z0-9./_-]*@sha256:[0-9a-f]{64}$/.test(plan.image)
    && typeof plan.source === 'string' && plan.source.startsWith('/')
    && !/[,\0\r\n"]/.test(plan.source) && !plan.source.split('/').slice(1).some(s => !s || s === '.' || s === '..'));
}

export function isolationOptions(plan: IsolationPlan): string[] {
  validPlan(plan);
  return ['--pull=never', ...(plan.profile ? ['--rm','--init'] : []), '--label', label + '=' + plan.generation, '--network', 'none',
    '--read-only', '--user', '65534:65534', '--cap-drop=ALL', '--security-opt=no-new-privileges',
    '--pids-limit=32', '--memory=64m', '--restart=no', '--tmpfs', '/data:' + scratch,
    '--mount', 'type=bind,source=' + plan.source + ',target=/project,readonly,bind-recursive=disabled',
    plan.image];
}

function empty(value: unknown) {
  return value != null && typeof value === 'object' && !Array.isArray(value) && !Object.keys(value).length;
}
export function currentEngine(engine: LocalEngine) {
  const id = engine(['info','--format','{{.ID}}']).toString().trim();
  requireMatch(uuid.test(id));
  return id;
}

function inspect(engine: LocalEngine, plan: IsolationPlan, receipt: IsolationReceipt, requireLive: boolean, unstarted = false, creation?: string) {
  validPlan(plan);
  requireMatch(typeof receipt.id === 'string' && fullId.test(receipt.id)
    && receipt.generation === plan.generation && currentEngine(engine) === receipt.engine);
  const rows = JSON.parse(engine(['container','inspect',receipt.id]).toString());
  requireMatch(Array.isArray(rows) && rows.length === 1);
  const row = rows[0];
  const host = row.HostConfig;
  const mount = row.Mounts[0];
  requireMatch(row.Id === receipt.id && row.Config.Labels[label] === plan.generation && row.Config.Image === plan.image
    && (!plan.profile || (host.AutoRemove === true && host.Init === true))
    && row.Config.User === '65534:65534' && host.NetworkMode === 'none' && host.Privileged === false
    && host.ReadonlyRootfs === true && host.PidMode === '' && host.IpcMode === 'private'
    && !host.Devices?.length && !host.DeviceRequests?.length && !host.VolumesFrom?.length && host.PublishAllPorts === false && empty(host.PortBindings)
    && host.RestartPolicy.Name === 'no' && host.PidsLimit === 32 && host.Memory === 64 * 1024 * 1024
    && JSON.stringify(host.CapDrop) === '["ALL"]' && !host.CapAdd?.length
    && JSON.stringify(host.SecurityOpt) === '["no-new-privileges"]'
    && host.Tmpfs['/data'] === scratch && Object.keys(host.Tmpfs).length === 1
    && row.Mounts.length === 1 && mount.Type === 'bind' && mount.Source === plan.source
    && mount.Destination === '/project' && mount.RW === false && mount.Propagation === 'rprivate'
    && host.Mounts.length === 1 && host.Mounts[0].BindOptions.NonRecursive === true
  );
  if(unstarted) {
    if (creation !== undefined) requireMatch(row.Config.Labels[creationLabel] === creation);
    requireMatch(plan.profile === 'offline-node' && row.State.Status === 'created' &&
      row.State.Running === false && row.State.StartedAt === '0001-01-01T00:00:00Z');
    return false;
  }
  requireMatch(typeof row.State.StartedAt === 'string' && row.State.StartedAt === receipt.started
    && Number.isFinite(Date.parse(receipt.started)) && Date.parse(receipt.started)>0
    && (row.State.Running === true || (row.State.Running === false && row.State.Status === 'exited'))
    && (!requireLive || (row.State.Running === true && row.State.Status === 'running'
      && row.State.Paused === false && empty(row.NetworkSettings.Ports)
      && Object.keys(row.NetworkSettings.Networks).length === 1 && Object.hasOwn(row.NetworkSettings.Networks, 'none'))));
  return row.State.Running === true;
}

export const creationLabel = 'com.sdable.preview.creation';

// Docker may accept create before its client writes --cidfile. The engine's
// create event supplies an independent, immutable ID. Never select a target
// by name or a list of containers, even on this dedicated engine.
export function recoverCreation(engine: LocalEngine, plan: IsolationPlan, owner: string, creation: unknown) {
  validPlan(plan);
  requireMatch(plan.profile === 'offline-node' && typeof creation === 'string' && uuid.test(creation));
  requireMatch(currentEngine(engine) === owner);
  const until = engine(['info', '--format', '{{.SystemTime}}']).toString().trim();
  requireMatch(Number.isFinite(Date.parse(until)));
  const events = engine([
    'events', '--since', '1', '--until', until, '--filter', 'type=container', '--filter', 'event=create',
    '--filter', 'label=' + creationLabel + '=' + creation, '--format', '{{json .}}',
  ]).toString().trim().split(/\r?\n/);
  if (events.length !== 1 || !events[0]) throw new Error('Missing or ambiguous engine creation event');
  const event = JSON.parse(events[0]);
  const id = event?.Actor?.ID;
  const attributes = event?.Actor?.Attributes;
  requireMatch(event?.Type === 'container' && event.Action === 'create' && event.scope === 'local'
    && attributes?.[creationLabel] === creation && attributes[label] === plan.generation
    && attributes.image === plan.image && typeof id === 'string' && fullId.test(id));
  inspect(engine, plan, { id, engine: owner, generation: plan.generation, started: '' }, false, true, creation);
  requireMatch(currentEngine(engine) === owner);
  return { id, engine: owner, generation: plan.generation };
}

// A created but never started container has no PID generation. A durable
// creation ID plus the complete policy is required. Docker rm never forces.
export function discardUnstarted(engine: LocalEngine, plan:IsolationPlan, id:string, owner:string) {
  inspect(engine,plan,{id,engine:owner,generation:plan.generation,started:''},false,true);
  requireMatch(currentEngine(engine)===owner && engine(['container','rm',id]).toString().trim()===id);
}

// No port mappings. Even after port reuse the bridge may only contact the
// original immutable container ID. Never forward Docker stdout on a failed check.
export function isolatedInstance(engine: LocalEngine, intended: IsolationPlan, saved: IsolationReceipt) {
  const plan = { ...intended };
  const receipt = { ...saved };
  function connection(timeout: number) {
    inspect(engine, plan, receipt, true);
    requireMatch(typeof receipt.namespace === 'string' && /^pid:\[[0-9]+\]$/.test(receipt.namespace));
    return ['exec','-i',receipt.id,'/bin/busybox','sh','-c',
      'test "$(/bin/busybox readlink /proc/self/ns/pid)" = "$1" || exit 73; exec /bin/busybox nc -w "$2" 127.0.0.1 8080',
      'sdable-bridge',receipt.namespace,String(timeout)];
  }
  function exchange(input: Buffer): Buffer {
    requireMatch(Buffer.isBuffer(input) && input.length > 0 && input.length <= 128 * 1024);
    // Recheck *inside* the exec process before reading stdin. An intervening
    // restart can preserve the Docker ID but cannot move this process to
    // another PID namespace. The shell fragment never contains request data.
    const response = engine(connection(3),input);
    requireMatch(Buffer.isBuffer(response) && response.length <= 8 * 1024 * 1024);
    inspect(engine, plan, receipt, true);
    return response;
  }
  return {
    exchange,
    stream<T>(open:(args:string[])=>T): T {
      return open(connection(30));
    },
    verify() { inspect(engine,plan,receipt,true); },
    probe(): Buffer {
      return exchange(Buffer.from('GET / HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n'));
    },
    remove(): void {
      if (inspect(engine, plan, receipt, false)) {
        inspect(engine, plan, receipt, true);
        // A separately issued Docker stop can hit a new start of the same
        // ID. Signal only the verified private namespace, without escalation.
        requireMatch(typeof receipt.namespace === 'string' && /^pid:\[[0-9]+\]$/.test(receipt.namespace));
        engine(['exec',receipt.id,'/bin/busybox','sh','-c',
          'test "$(/bin/busybox readlink /proc/self/ns/pid)" = "$1" || exit 73; exec /bin/busybox kill -TERM 1',
          'sdable-stop',receipt.namespace]);
        const deadline=Date.now()+5000;
        if(plan.profile) {
          while (engine(['ps','-aq','--no-trunc','--filter','id='+receipt.id]).toString().trim()) {
            requireMatch(Date.now()<deadline && currentEngine(engine)===receipt.engine);
          }
          requireMatch(currentEngine(engine)===receipt.engine);
          return;
        }
        while (inspect(engine,plan,receipt,false)) requireMatch(Date.now()<deadline);
      }
      // Recheck the start generation after waiting. Never force-remove a
      // restarted container if it comes back between inspection and removal.
      requireMatch(!inspect(engine, plan, receipt, false));
      requireMatch(engine(['container','rm',receipt.id]).toString().trim() === receipt.id);
    },
  };
}

// Obtain the engine ID before creation. Never reconstruct ownership from a
// name, a published address or a container selected only by a label.
export function bindInstance(engine: LocalEngine, plan: IsolationPlan, expectedEngine: string, id: string): IsolationReceipt {
  validPlan(plan);
  requireMatch(typeof id === 'string' && fullId.test(id) && currentEngine(engine) === expectedEngine);
  const started = engine(['container','inspect','--format','{{.State.StartedAt}}',id]).toString().trim();
  requireMatch(Number.isFinite(Date.parse(started)) && Date.parse(started) > 0);
  const receipt = {id, engine:expectedEngine, generation:plan.generation, started};
  inspect(engine, plan, receipt, true);
  try {
    const namespace=engine(['exec',id,'/bin/busybox','readlink','/proc/self/ns/pid']).toString().trim();
    requireMatch(/^pid:\[[0-9]+\]$/.test(namespace));
    inspect(engine,plan,receipt,true);
    return {...receipt, namespace};
  } catch (failure) {
    // We already observed a fully verified live generation. A rollback still
    // has to revalidate it before making any change.
    try { isolatedInstance(engine,plan,receipt).remove(); }
    catch (rollback) { throw new AggregateError([failure,rollback],'Isolation binding and rollback failed'); }
    throw failure;
  }
}

// The Host samples the listener inside its Job. Pin a dedicated relay process
// for one instance. Reusing its port or moving to another Job member requires
// a new binding, even if the executable is identical.
export interface RelayIdentity {
  generation: string;
  port: number;
  pid: number;
  started: string;
  executablePath: string;
}
export function bindRelay(receipt: IsolationReceipt, listener: RelayIdentity, expectedPid: number) {
  requireMatch(typeof listener.generation === 'string' && !!listener.generation && Number.isSafeInteger(expectedPid) && expectedPid > 1 && listener.pid === expectedPid
    && typeof listener.started === 'string' && !!listener.started && typeof listener.executablePath === 'string'
    && !!listener.executablePath && Number.isInteger(listener.port) && listener.port > 0 && listener.port <= 65535);
  const pinned = {...listener};
  const owner = {...receipt};
  return (current: RelayIdentity, instance: IsolationReceipt) => {
    requireMatch(current.generation === pinned.generation && current.pid === pinned.pid && current.started === pinned.started && current.port === pinned.port
      && current.executablePath === pinned.executablePath && instance.id === owner.id
      && instance.engine === owner.engine && instance.generation === owner.generation && instance.started === owner.started && instance.namespace === owner.namespace);
  };
}
