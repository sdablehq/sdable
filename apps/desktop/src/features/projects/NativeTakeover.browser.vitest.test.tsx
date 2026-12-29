import { afterEach, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';
import { cleanup, render } from 'vitest-browser-react/pure';
import { mockIPC, clearMocks } from '@tauri-apps/api/mocks';
import { locales } from '../../i18n/locales';
import { takeOverNativePreview } from '../../lib/desktop';
import type { AttemptServiceBinding } from '../../types/runtime';
import { ExecutionPreview } from './ExecutionPreview';

afterEach(async () => {
  await cleanup();
  clearMocks();
});

it('native Preview explicitly requests takeover and permits retry until the operation settles', async () => {
  const selected: AttemptServiceBinding = {
    projectId: 'P',
    changeId: 'C',
    attemptId: 'one',
    serviceId: 'native',
    runtimeRevision: 1,
    runtimeBasisDigest: 'basis',
    runtimeInstanceName: 'instance',
    worktreePath: 'workspace',
    state: 'ready',
    observations: [],
    preview: { kind: 'tauri', state: 'ready', presentation: 'nativeWindow' },
  };
  const present = vi.fn();
  const panel = (busy: boolean, pending = false) => (
    <ExecutionPreview
      services={[selected]}
      selected={selected}
      captures={[]}
      locale="zh-CN"
      t={locales['zh-CN']}
      busy={busy}
      previewTakeoverPending={pending}
      presenting={false}
      onService={vi.fn()}
      onRefresh={vi.fn()}
      onCapture={vi.fn()}
      onPresent={present}
      onDeleteCapture={vi.fn()}
    />
  );
  const view = await render(panel(true));
  const button = (label: string) =>
    Array.from(view.container.querySelectorAll('button')).find((item) => item.textContent?.trim() === label)!;
  await userEvent.click(button('停止 Agent 并接管'));
  expect(present).toHaveBeenCalledWith(true);
  await view.rerender(panel(false, true));
  await userEvent.click(button('重试接管'));
  expect(present).toHaveBeenCalledTimes(2);
  await view.rerender(panel(false));
  await userEvent.click(button(locales['zh-CN'].tauriPreviewShowWindow));
  expect(present).toHaveBeenLastCalledWith(false);
});

it.each([true, false])(
  'presents within the same takeover request and always releases the viewer (%s)',
  async (ok) => {
    const calls: string[] = [];
    mockIPC((command, args) => {
      calls.push(command);
      if (command === 'begin_preview_view') return 'viewer';
      if (command === 'takeover_preview_browser') {
        expect(args).toMatchObject({ leaseId: 'viewer', native: true, serviceId: 'native' });
        if (!ok) throw new Error('busy');
      }
      if (command === 'end_preview_activity') expect(args).toMatchObject({ leaseId: 'viewer' });
      return undefined;
    });
    const pending = takeOverNativePreview('P', 'one', 'native');
    if (ok) await pending;
    else await expect(pending).rejects.toThrow();
    expect(calls).toEqual(['begin_preview_view', 'takeover_preview_browser', 'end_preview_activity']);
  },
);
