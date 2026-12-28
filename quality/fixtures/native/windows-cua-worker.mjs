import assert from 'node:assert/strict';
import { text } from 'node:stream/consumers';
import { withCua } from '../../../previews/tauri/src/cua-sdk.ts';

const { pipe, driver, pid, window_id, file } = JSON.parse(await text(process.stdin));
await withCua(pipe, async call => {
  const { windows } = await call('list_windows', { pid });
  assert.ok(windows.every(w => w.pid === pid));
  assert.ok(windows.some(w => w.window_id === window_id && w.title === 'Sdable window probe'));
  const observe = () => call('get_window_state', {
    pid, window_id, max_elements: 100, max_depth: 12,
    include_screenshot: true, screenshot_out_file: file,
  });
  const state = await observe();
  assert.equal(state.pid, pid);
  assert.equal(state.window_id, window_id);
  assert.equal(state.app_name, 'WindowProbe.exe');
  assert.equal(state.window_title, 'Sdable window probe');
  const edit = state.elements.find(e => e.role === 'Edit');
  assert.ok(edit.enabled && edit.actions.includes('set_value') && edit.value === 'fixture');
  assert.ok(state.snapshot_id && edit.element_token);
  await call('set_value', { pid, window_id, snapshot_id: state.snapshot_id,
    element_token: edit.element_token, value: 'sdable-probe' });
}, driver);
