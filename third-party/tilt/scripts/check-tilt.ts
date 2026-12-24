import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { withTiltUpstream } from './tilt-upstream.ts';
import { readTiltNotices } from './tilt-notices.ts';

const root = fileURLToPath(new URL('..', import.meta.url));
await withTiltUpstream({
  root,
  command: async (file, args) => {
    const result = spawnSync(file, args, { encoding: 'utf8', timeout: 30000, windowsHide: true });
    if (result.error) throw result.error;
    return { status: result.status, stdout: result.stdout };
  },
}, async ({ binary, distribution }) => {
  const notices = readTiltNotices(binary, root, distribution.platform === 'win32-x64');
  if (!notices.length) throw new Error('Missing Tilt notices');
  console.log('Verified upstream Tilt', distribution.version, distribution.platform, notices.length);
});
