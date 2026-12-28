import { test } from 'vitest';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import {
  existsSync,
  linkSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { stageOfflineProject } from './isolated-project.ts';

function fixture() {
  const base = realpathSync(mkdtempSync(join(tmpdir(), 'sdable-offline-test-')));
  const root = join(base, 'src'),
    archives = join(base, 'cache'),
    out = join(base, 'snapshot');
  mkdirSync(root);
  mkdirSync(archives);
  const files = ['package.json', 'package-lock.json', 'main.js'];
  const project = { root, archives, files };
  const digest = createHash('sha512').update('tarball').digest();
  const archive = join(archives, digest.toString('hex') + '.tgz');
  writeFileSync(archive, 'tarball');
  writeFileSync(join(root, 'package.json'), JSON.stringify({ main: 'main.js' }));
  writeFileSync(join(root, 'main.js'), 'console.log(1)');
  writeFileSync(join(root, '.npmrc'), 'unavailable');
  const dependency = {
    integrity: 'sha512-' + digest.toString('base64'),
    resolved: 'https://registry.npmjs.org/pkg/-/pkg-1.0.0.tgz',
  };
  function lock(item: unknown) {
    writeFileSync(
      join(root, 'package-lock.json'),
      JSON.stringify({ lockfileVersion: 3, packages: { '': {}, 'node_modules/pkg': item } }),
    );
  }
  lock(dependency);
  return {
    root,
    out,
    project,
    dependency,
    lock,
    archive,
    clean: () => rmSync(base, { recursive: true, force: true }),
  };
}

test('only the selected files and integrity-checked archives reach the private snapshot', () => {
  const f = fixture();
  try {
    stageOfflineProject(f.project, f.out);
    assert.equal(existsSync(join(f.out, '.npmrc')), false);
    const lock = (dir: string) =>
      JSON.parse(readFileSync(join(dir, 'package-lock.json'), 'utf8')).packages['node_modules/pkg'];
    assert.match(lock(f.out).resolved, /^file:sdable-archives\/[a-f0-9]{128}\.tgz$/);
    assert.deepEqual(lock(f.root), f.dependency);
  } finally {
    f.clean();
  }
});

test('offline projects reject traversal, credentials, aliases and linked inputs before publishing', () => {
  const f = fixture();
  try {
    writeFileSync(join(f.root, 'npm-shrinkwrap.json'), '{}');
    linkSync(join(f.root, '.npmrc'), join(f.root, 'alias.js'));
    for (const name of [
      'npm-shrinkwrap.json',
      'NPM-SHRINKWRAP.JSON',
      '.npmrc',
      'private/.env',
      '../a',
      'C:/b',
      'c\\a',
      'NUL.js',
      'main.js:secret',
      'node_modules/a',
      'alias.js',
      'MAIN.JS',
    ]) {
      assert.throws(() => stageOfflineProject({ ...f.project, files: [...f.project.files, name] }, f.out));
      assert.equal(existsSync(f.out), false);
    }
  } finally {
    f.clean();
  }
});

test('no mutable registry, git, workspace or mismatched archive fallback', () => {
  const f = fixture();
  try {
    for (const change of [
      { resolved: 'file:../a' },
      { resolved: 'git+ssh://invalid' },
      { resolved: 'https://registry.npmjs.org.evil/pkg.tgz' },
      { link: true },
      { integrity: '' },
    ]) {
      f.lock({ ...f.dependency, ...change });
      assert.throws(() => stageOfflineProject(f.project, f.out), /pinned/);
    }
    f.lock(f.dependency);
    writeFileSync(f.archive, 'other bytes');
    assert.throws(() => stageOfflineProject(f.project, f.out), /integrity mismatch/);
    assert.equal(existsSync(f.out), false);
  } finally {
    f.clean();
  }
});
