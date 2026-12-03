import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { join } from 'node:path';
import {
  applicationBuildContextFromEnvironment,
  appendTauriConfiguration,
  buildContextEnvironment,
} from '../../../tooling/build/src/application-build-context.ts';
import { debugFrontendEnvironment, debugFrontendOutput } from './frontend-output.ts';

const productRoot = fileURLToPath(new URL('..', import.meta.url));
const resolved = applicationBuildContextFromEnvironment();
const args = appendTauriConfiguration(process.argv.slice(2), resolved.context);
const separator = args.indexOf('--');
const options = separator < 0 ? args : args.slice(0, separator);
const debugBuild = args[0] === 'build' && (options.includes('--debug') || options.includes('-d'));
const debugDev = args[0] === 'dev' && !options.includes('--release');
if (debugBuild) {
  args.splice(options.length, 0, '--config', JSON.stringify({ build: { frontendDist: `../${debugFrontendOutput}` } }));
}
if (debugBuild || debugDev) args.splice(1, 0, '--features', 'desktop-automation');
const result = spawnSync('pnpm', ['exec', 'tauri', ...args], {
  cwd: productRoot,
  stdio: 'inherit',
  env: {
    ...buildContextEnvironment(process.env, resolved),
    [debugFrontendEnvironment]: debugBuild ? '1' : undefined,
    ...(debugBuild ? { VITE_SDABLE_TEST_AUTOMATION: '1' } : {}),
    TAURI_APP_PATH: join(productRoot, 'host'),
    TAURI_FRONTEND_PATH: productRoot,
  },
});
if (result.error) throw result.error;
process.exitCode = result.status ?? 1;
