import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, realpathSync, renameSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
export function prepareOfflineFixture(base) {
  const root = join(base, 'source'),
    archives = join(base, 'cache');
  for (const dir of [root, archives]) mkdirSync(dir, { recursive: true });
  const marker = randomUUID();
  writeFileSync(join(root, 'input'), marker);
  copyFileSync(join(import.meta.dirname, 'isolated-node-project.mjs'), join(root, 'server.mjs'));
  const ws = realpathSync(join(import.meta.dirname, '../../../previews/web/node_modules/ws'));
  const npm = join(dirname(process.execPath), 'node_modules/npm/bin/npm-cli.js');
  const file = execFileSync(
    process.execPath,
    [npm, 'pack', '--cache', join(base, 'npm'), '--offline', '--ignore-scripts', '--silent', ws],
    { cwd: base, windowsHide: true, encoding: 'utf8' },
  ).trim();
  assert.equal(file, 'ws-8.23.0.tgz');
  const digest = createHash('sha512')
    .update(readFileSync(join(base, file)))
    .digest();
  renameSync(join(base, file), join(archives, digest.toString('hex') + '.tgz'));
  const manifest = {
    name: 'preview',
    version: '1.0.0',
    private: true,
    main: 'server.mjs',
    scripts: { postinstall: 'exit 25' },
    dependencies: { ws: '8.23.0' },
  };
  const lock = {
    lockfileVersion: 3,
    packages: {
      '': manifest,
      'node_modules/ws': {
        version: '8.23.0',
        resolved: 'https://registry.npmjs.org/ws/-/' + file,
        integrity: 'sha512-' + digest.toString('base64'),
      },
    },
  };
  writeFileSync(join(root, 'package.json'), JSON.stringify(manifest));
  writeFileSync(join(root, 'package-lock.json'), JSON.stringify(lock));

  return {
    marker,
    project: { root, archives, files: ['package.json', 'package-lock.json', 'server.mjs', 'input'] },
  };
}
