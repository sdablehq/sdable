import assert from 'node:assert/strict';
import { test } from 'vitest';
import { recoverCreation, creationLabel, isolatedNodeImage, bindInstance, bindRelay, isolatedInstance, isolationOptions } from './isolated-instance.ts';

const plan = {
  generation:'fc5c860b-d547-44f1-95c4-b5177c102626', image:'test@sha256:'+'b'.repeat(64), source:'/mnt/c/test project',
};
const receipt = {namespace:'pid:[408100]',generation:plan.generation, id:'d'.repeat(64), engine:'43591b95-91c2-471a-91b9-68449c66ceb6', started:'2026-12-28T12:00:00.123456789Z'};
function fixture() {
  const row = {
    Id: receipt.id,
    Config:{ Labels:{'com.sdable.preview.generation':plan.generation}, Image:plan.image, User:'65534:65534' },
    HostConfig:{
      NetworkMode:'none', Privileged:false, ReadonlyRootfs:true, PublishAllPorts:false, PortBindings:{},
      PidMode:'', IpcMode:'private', RestartPolicy:{Name:'no'}, PidsLimit:32, Memory:67108864,
      CapDrop:['ALL'], SecurityOpt:['no-new-privileges'], Tmpfs:{'/data':'rw,noexec,nosuid,nodev,size=8m'},
      Mounts:[{BindOptions:{NonRecursive:true}}],
    },
    State:{Running:true,Status:'running',Paused:false,StartedAt:receipt.started},
    Mounts:[{Type:'bind',Source:plan.source,Destination:'/project',RW:false,Propagation:'rprivate'}],
    NetworkSettings:{Ports:{},Networks:{none:{}}},
  };
  const changes:string[][] = [];
  let after: (() => void) | undefined;
  const engine = (args:string[]) => {
    if (args[0]==='info') return Buffer.from(receipt.engine);
    if (args[1]==='inspect') return Buffer.from(args.includes('--format') ? receipt.started : JSON.stringify([row]));
    if (args[0]==='exec' && args[3]==='readlink') return Buffer.from('pid:[408100]');
    changes.push(args);
    after?.();
    return Buffer.from(['stop','rm'].includes(args[1] ?? '') ? receipt.id : 'body');
  };
  return { engine,row,changes,swap(fn:()=>void) {after=fn;} };
}

test('the probe never publishes a port, takes an option as an image or mounts a subtree recursively',()=>{
  const args=isolationOptions(plan);
  assert.equal(args[args.indexOf('--network')+1],'none');
  assert.ok(!args.some(arg=>arg.startsWith('--publish')));
  assert.ok(args.includes('type=bind,source=/mnt/c/test project,target=/project,readonly,bind-recursive=disabled'));
  for (const source of ['/', '../source','/etc/../other','/project,ro=false','/data\n']) {
    assert.throws(()=>isolationOptions({...plan,source}));
  }
  assert.throws(()=>isolationOptions({...plan,image:'--privileged'}));
});

test('the client never acts on short IDs, unrelated runs, or changed mounts and networking',()=>{
  for (const change of [
    {Privileged:true},{ReadonlyRootfs:false},{PublishAllPorts:true},{NetworkMode:'bridge'},
    {CapAdd:['NET_ADMIN']},{PidMode:'host'},{IpcMode:'host'},{SecurityOpt:[]},
    {Mounts:[{BindOptions:{NonRecursive:false}}]}, {Devices:[{}]}, {PortBindings:{'8080/tcp':[]}},
  ]) {
    const {row,engine,changes}=fixture();
    Object.assign(row.HostConfig,change);
    const instance=isolatedInstance(engine,plan,receipt);
    assert.throws(()=>instance.probe());
    assert.throws(()=>instance.remove());
    assert.deepEqual(changes,[]);
  }
  const {engine,row,changes}=fixture();
  assert.throws(()=>bindInstance(engine,plan,receipt.engine,receipt.id.slice(0,12)));
  assert.throws(()=>isolatedInstance(engine,{...plan,source:'/other'},receipt).remove());
  row.Mounts[0]!.RW=true;
  assert.throws(()=>isolatedInstance(engine,plan,receipt).probe());
  assert.deepEqual(changes,[]);
});

test('a restart during IO invalidates both response bytes and the old removal receipt',()=>{
  const {engine,changes,swap,row}=fixture();
  const bound=bindInstance(engine,plan,receipt.engine,receipt.id);
  const instance=isolatedInstance(engine,plan,bound);
  swap(()=>{row.State.StartedAt='2026-12-28T12:00:01Z';});
  assert.throws(()=>instance.probe());
  assert.throws(()=>instance.remove());
  assert.equal(changes.length,1);
  assert.deepEqual(changes[0]?.slice(0,3),['exec','-i',receipt.id]);
});

test('a relay is pinned to a process generation and an immutable isolation receipt',()=>{
  const member={generation:'host-1',port:32768,pid:80,started:'178',executablePath:'relay.exe'};
  const check=bindRelay(receipt,member,80);
  check(member,receipt);
  for (const override of [{generation:'host-2'},{pid:81},{started:'179'},{port:32769},{executablePath:'other.exe'}]) {
    assert.throws(()=>check({...member,...override},receipt));
  }
  for (const override of [{started:'other'},{engine:'other'},{generation:'other'},{id:'c'.repeat(64)}]) {
    assert.throws(()=>check(member,{...receipt,...override}));
  }
});

test('recovery only deletes stopped instances of the original generation',()=>{
  const {engine,row,changes,swap}=fixture();
  const instance=isolatedInstance(engine,plan,receipt);
  swap(()=>{row.State.StartedAt='2026-12-28T12:00:02Z';});
  assert.throws(()=>instance.remove());
  assert.equal(changes.length,1);
  assert.deepEqual(changes[0]?.slice(0,2),['exec',receipt.id]);
  assert.equal(changes[0]?.at(-1),receipt.namespace);
  const recovered=fixture();
  recovered.row.State.Running=false;
  recovered.row.State.Status='exited';
  const stopped=isolatedInstance(recovered.engine,plan,receipt);
  assert.throws(()=>stopped.probe());
  assert.deepEqual(recovered.changes,[]);
  stopped.remove();
  assert.deepEqual(recovered.changes,[['container','rm',receipt.id]]);
});

test('missing CID recovery needs unique engine evidence and a never-started matching policy', () => {
  const creation = '55555555-5555-4444-8888-555555555555';
  const { row, engine, changes } = fixture();
  const profile = { ...plan, image: isolatedNodeImage, profile: 'offline-node' as const };
  Object.assign(row.HostConfig, { Init: true, AutoRemove: true });
  Object.assign(row.State, { Running: false, Status: 'created', StartedAt: '0001-01-01T00:00:00Z' });
  Object.assign(row.Config.Labels, { [creationLabel]: creation });
  row.Config.Image = profile.image;
  const event = {
    Type: 'container', Action: 'create', scope: 'local',
    Actor: { ID: receipt.id, Attributes: { ...row.Config.Labels, image: profile.image } },
  };
  const valid = JSON.stringify(event);
  let events = valid;
  const command = (args: string[]) => {
    if (args[0] === 'events') return Buffer.from(events);
    if (args.includes('{{.SystemTime}}')) return Buffer.from(receipt.started);
    return engine(args);
  };
  const recover = () => recoverCreation(command, profile, receipt.engine, creation);
  assert.equal(recover().id, receipt.id);
  for (events of ['', valid + '\n' + valid, valid.replace(creation, receipt.engine),
    valid.replace(receipt.id, 'a'.repeat(64)), valid.replace('create', 'start')]) {
    assert.throws(recover);
  }
  events = valid;
  row.State.StartedAt = receipt.started;
  assert.throws(recover);
  row.State.StartedAt = '0001-01-01T00:00:00Z';
  Object.assign(row.Config.Labels, { [creationLabel]: receipt.engine });
  assert.throws(recover);
  assert.deepEqual(changes, []);
});
