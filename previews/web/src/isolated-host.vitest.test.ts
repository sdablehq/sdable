import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, vi } from 'vitest';
import { isolatedHost } from './isolated-host.ts';

const backend = vi.hoisted(() => ({
  provision: vi.fn(),
  service: vi.fn(),
  bind: vi.fn(),
  recover: vi.fn(),
}));
vi.mock('./windows-rootless.ts', () => ({ windowsRootless: backend.provision }));
vi.mock('./isolated-service.ts', () => ({ isolatedService: backend.service }));
vi.mock('./isolated-adapter.ts', () => ({ isolatedAdapter: backend.bind }));

test('Host owns the backend, ledger and helper across bind and recovery', async () => {
  const distribution = 'Sdable-P20-1234567';
  const ledger = join(tmpdir(), 'host-ledger');
  const helper = join(tmpdir(), 'writer-lock');
  expect(() => isolatedHost(distribution, 'relative', helper)).toThrow(/Host isolation paths/);
  expect(backend.provision).not.toHaveBeenCalled();
  const engine = {};
  const service = { recoverAfterExit: backend.recover };
  backend.provision.mockReturnValue(engine);
  backend.service.mockReturnValue(service);
  backend.recover.mockResolvedValue(['generation']);
  const host = isolatedHost(distribution, ledger, helper);
  const project = { root: tmpdir() } as Parameters<typeof host.bind>[0];
  const authorization = { workspace: tmpdir() } as Parameters<typeof host.bind>[1];
  host.bind(project, authorization);
  expect(backend.provision).toHaveBeenCalledWith(distribution);
  expect(backend.service).toHaveBeenCalledWith(engine, ledger, helper);
  expect(backend.bind).toHaveBeenCalledWith(service, project, authorization, helper);
  expect(await host.recoverAfterExit()).toEqual(['generation']);
});
