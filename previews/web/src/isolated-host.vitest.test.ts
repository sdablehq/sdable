import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { runComponent } from '@sdable/service-runtime/run-path';
import { expect, test, vi } from 'vitest';
import { buildWriterLock } from '../../../tooling/build/src/writer-lock-helper.ts';
import { isolatedHost } from './isolated-host.ts';

const backend = vi.hoisted(() => ({
  check: vi.fn(), provision: vi.fn(), service: vi.fn(), bind: vi.fn(), recover: vi.fn(),
  observe: vi.fn(), stop: vi.fn(),
}));
vi.mock('./windows-rootless.ts', () => ({ assertWindowsProvision: backend.check, windowsRootless: backend.provision }));
vi.mock('./isolated-service.ts', () => ({ isolatedService: backend.service }));
vi.mock(import('./isolated-adapter.ts'), async (original) => ({ ...await original(), isolatedAdapter: backend.bind }));
vi.mock('@sdable/service-runtime/process-group', () => ({
  observeResource: backend.observe, stopResource: backend.stop,
}));

test('restart accepts only an exited matching Job under the original Host root', async () => {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'sdable-restart-')));
  try {
    const runtimeRoot = join(root, 'runtime');
    const workspace = join(root, 'workspace');
    const runId = 'attempt::service';
    const runDirectory = join(runtimeRoot, 'attempts', runComponent(runId));
    mkdirSync(runDirectory, { recursive: true });
    mkdirSync(workspace);
    const generation = '1:original';
    const resourceHostPath = join(root, 'host');
    const resourceContext = { resourceHostPath, resourceTicket: {
      generation, recordPath: join(runDirectory, 'resource-owner.json'),
    } };
    const helperPath = process.env.SDABLE_BUNDLE_WRITER_LOCK ?? buildWriterLock(join(import.meta.dirname, '../../..'));
    const provision = { distribution: 'Sdable-P20-1234567', runtimeRoot, resourceHostPath, helperPath };
    const auth = { runId, runDirectory, workspace, runtimeRoot, resourceContext };
    backend.check.mockImplementationOnce(() => { throw new Error('Unsupported backend'); });
    expect(() => isolatedHost(provision)).toThrow(/Unsupported/);
    const host = isolatedHost(provision);
    expect(backend.check).toHaveBeenCalledWith(provision.distribution);
    const project = { root: workspace, archives: join(root, 'cache'), files: [] };
    const marker = join(runDirectory, 'isolation-owner.json');
    expect(() => isolatedHost({ ...provision, runtimeRoot: 'relative' })).toThrow(/Host isolation paths/);
    await expect(host.prepare({ ...auth, workspace: root })).rejects.toThrow(/scope/);
    await expect(host.prepare({ ...auth, runId: 'bad::other' })).rejects.toThrow(/scope/);
    backend.observe.mockReturnValue({ generation, phase: 'prepared', members: [] });
    await host.prepare(auth);
    await expect(host.prepare(auth)).rejects.toThrow(/needs recovery/);
    const original = readFileSync(marker, 'utf8');
    writeFileSync(marker, JSON.stringify({ ...JSON.parse(original), id: '../other' }));
    await expect(host.recoverAfterExit()).rejects.toThrow(/Unresolved/);
    writeFileSync(marker, original);
    for (const state of [
      { generation, phase: 'prepared', members: [] },
      { generation, phase: 'spawned', members: [{ pid: 42 }] },
      { generation: '2:new', phase: 'stopped', members: [] },
    ]) {
      backend.observe.mockReturnValue(state);
      await expect(host.recoverAfterExit()).rejects.toThrow(/Unresolved/);
      expect(readFileSync(marker, 'utf8')).toBe(original);
    }
    expect(backend.stop).not.toHaveBeenCalled();
    expect(backend.provision).not.toHaveBeenCalled();
    const service = { recoverAfterExit: backend.recover };
    const engine = {};
    backend.provision.mockReturnValue(engine);
    backend.service.mockReturnValue(service);
    expect(() => host.bind(project, auth)).toThrow(/Inactive/);
    const other = join(root, 'unrelated');
    mkdirSync(other);
    expect(() => host.bind({ ...project, root: other }, { ...auth, workspace: other })).toThrow(/Stale/);
    expect(backend.provision).not.toHaveBeenCalled();
    backend.observe.mockReturnValue({ generation, phase: 'spawned', members: [{ pid: process.pid }] });
    host.bind(project, auth);
    const directory = join(runDirectory, 'isolated-' + JSON.parse(original).id);
    expect(backend.service).toHaveBeenCalledWith(engine, join(directory, 'ledger'), helperPath);
    expect(backend.bind).toHaveBeenCalledWith(service, project, auth, helperPath, directory);
    backend.observe.mockReturnValue({ generation, phase: 'spawned', members: [] });
    backend.stop.mockReturnValue(false);
    await expect(host.recoverAfterExit()).rejects.toThrow(/Unresolved/);
    expect(backend.stop).toHaveBeenCalledWith(resourceContext, false);
    expect(backend.recover).not.toHaveBeenCalled();
    backend.observe.mockReturnValue({ generation, phase: 'stopped', members: [] });
    backend.recover.mockRejectedValueOnce(new Error('Unavailable engine'));
    await expect(host.recoverAfterExit()).rejects.toThrow(/Unresolved/);
    expect(readFileSync(marker, 'utf8')).toBe(original);
    const published = '6639da88-2cfc-46d8-a859-fe2c1a412629';
    const receipt = join(directory, 'offline-node.json');
    const record = { ticket: generation, workspace, runId, generation: published };
    writeFileSync(receipt, JSON.stringify({ ...record, ticket: '2:other' }));
    await expect(host.recoverAfterExit()).rejects.toThrow(/Unresolved/);
    writeFileSync(receipt, JSON.stringify(record));
    await expect(host.recoverAfterExit()).rejects.toThrow(/Unresolved/);
    const instance = join(directory, 'ledger', 'instance-' + published);
    mkdirSync(instance);
    const bound = join(instance, 'isolation-bound.json');
    writeFileSync(bound, JSON.stringify({ generation: 'different' }));
    await expect(host.recoverAfterExit()).rejects.toThrow(/Unresolved/);
    writeFileSync(bound, JSON.stringify({ generation: published }));
    backend.recover.mockResolvedValueOnce([]);
    await expect(host.recoverAfterExit()).rejects.toThrow(/Unresolved/);
    expect(readFileSync(marker, 'utf8')).toBe(original);
    backend.recover.mockResolvedValue([published]);
    const next = isolatedHost(provision);
    expect(await next.recoverAfterExit()).toEqual([published]);
    expect(existsSync(marker)).toBe(false);
    expect(await next.recoverAfterExit()).toEqual([]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}, 30000);
