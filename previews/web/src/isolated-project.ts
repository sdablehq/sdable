import { createHash } from 'node:crypto';
import {
  closeSync,
  fstatSync,
  lstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  realpathSync,
  writeFileSync,
} from 'node:fs';
import { dirname, isAbsolute, join, relative, sep } from 'node:path';

// The Host selects a snapshot and a read-only, content-addressed npm store.
// No project-defined registry, credentials, lifecycle hooks or host npm process.
export interface OfflineProject {
  root: string;
  files: readonly string[];
  archives: string;
}

function checkedFile(root: string, name: string, limit: number) {
  const path = join(root, name);
  let current = root;
  for (const part of name.split('/')) {
    current = join(current, part);
    if (lstatSync(current).isSymbolicLink()) throw new Error('Linked project input');
  }
  if (realpathSync(path) !== path) throw new Error('Unexpected project input path');
  const before = lstatSync(path);
  if (!before.isFile() || before.nlink !== 1 || before.size > limit) throw new Error('Invalid project input');
  const fd = openSync(path, 'r');
  try {
    const opened = fstatSync(fd);
    if (
      opened.dev !== before.dev ||
      opened.ino !== before.ino ||
      opened.size !== before.size ||
      realpathSync(path) !== path
    )
      throw new Error('Project input changed');
    const data = readFileSync(fd);
    if (data.length !== before.size) throw new Error('Project input changed');
    return data;
  } finally {
    closeSync(fd);
  }
}

function fileName(name: string) {
  if (
    name.toLowerCase() === 'npm-shrinkwrap.json' ||
    name.length > 240 ||
    name
      .split('/')
      .some(
        (part) =>
          !/^[a-zA-Z0-9_@-][a-zA-Z0-9_@.-]*$/.test(part) ||
          part.endsWith('.') ||
          /^(node_modules|sdable-archives|con|aux|prn|nul|com[0-9]|lpt[0-9])$/i.test(part.split('.')[0]!),
      )
  ) {
    throw new Error('Unsupported project filename');
  }
}

export function stageOfflineProject(project: OfflineProject, destination: string) {
  const { root, files, archives } = project;
  for (const base of [root, archives, dirname(destination)]) {
    if (!isAbsolute(base) || realpathSync(base) !== base || !lstatSync(base).isDirectory())
      throw new Error('Invalid project staging root');
  }
  for (const path of [destination, archives]) {
    const rel = relative(root, path);
    if (!isAbsolute(rel) && !rel.startsWith('..' + sep))
      throw new Error('Staging must be outside the project');
  }
  if (files.length > 1024) throw new Error('Project input limit');
  const names = new Set<string>();
  let budget = 4 * 1024 * 1024;
  const staged = new Map<string, Buffer>();
  for (const name of files) {
    fileName(name);
    if (names.has(name.toLowerCase())) throw new Error('Duplicate project input');
    names.add(name.toLowerCase());
    const data = checkedFile(root, name, budget);
    budget -= data.length;
    staged.set(name, data);
  }
  const pkg = JSON.parse(staged.get('package.json')?.toString() ?? 'null');
  const lock = JSON.parse(staged.get('package-lock.json')?.toString() ?? 'null');
  if (
    !pkg ||
    typeof pkg.main !== 'string' ||
    !staged.has(pkg.main) ||
    !/\.[cm]?js$/.test(pkg.main) ||
    pkg.workspaces ||
    lock?.lockfileVersion !== 3 ||
    !lock.packages?.[''] ||
    lock.dependencies
  )
    throw new Error('Expected a Node entry point and npm v3 lock');
  const packages = Object.keys(lock.packages);
  if (packages.length > 256) throw new Error('Dependency count limit');
  for (const name of packages) {
    if (name === '') continue;
    const item = lock.packages[name];
    if (
      !/^(?:node_modules\/(?:@[\w.-]+\/)?[\w-][\w.-]*\/?)+$/.test(name) ||
      name.split('/').includes('..') ||
      item.link ||
      item.inBundle ||
      typeof item.integrity !== 'string' ||
      !/^sha512-[A-Za-z0-9+/]{86}==$/.test(item.integrity) ||
      typeof item.resolved !== 'string' ||
      !/^https:\/\/registry\.npmjs\.org\/[^?#\\\s]+\.tgz$/.test(item.resolved)
    )
      throw new Error('Expected pinned npm archives');
    const digest = Buffer.from(item.integrity.slice(7), 'base64').toString('hex');
    const file = digest + '.tgz';
    const local = 'sdable-archives/' + file;
    if (!staged.has(local)) {
      const bytes = checkedFile(archives, file, budget);
      if (createHash('sha512').update(bytes).digest('hex') !== digest)
        throw new Error('Archive integrity mismatch');
      budget -= bytes.length;
      staged.set(local, bytes);
    }
    item.resolved = 'file:' + local;
  }
  staged.set('package-lock.json', Buffer.from(JSON.stringify(lock)));
  mkdirSync(destination);
  for (const [name, bytes] of staged) {
    const path = join(destination, name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, bytes, { flag: 'wx' });
  }
}
