import type { TestContext } from "vitest";
import type { TiltNoticeManifest } from "../../../third-party/tilt/scripts/tilt-notices.ts";
import { required } from "../../fixtures/assertions.ts";
import { test, beforeAll } from 'vitest';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, readFileSync, rmSync, cpSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { execFileSync } from 'node:child_process';
import { ensureTilt } from '../../material-inputs/tilt.ts';
import { readTiltNotices } from '../../../third-party/tilt/scripts/tilt-notices.ts';

function fixture(t: TestContext) {
  const root = mkdtempSync(join(tmpdir(), 'sdable-tilt-notices-'));
  t.onTestFinished(() => rmSync(root, { recursive: true, force: true }));
  return root;
}

let material: Awaited<ReturnType<typeof ensureTilt>>;
beforeAll(async () => { material = await ensureTilt(process.cwd()); }, 120_000);

test('upstream Tilt retains replacements and rejects binary or notice tampering', { timeout: 120_000 }, async t => {
  const root = fixture(t);
  cpSync('third-party/tilt', root, { recursive: true });
  const manifest = JSON.parse(readFileSync(join(root, 'manifest.json'), 'utf8')) as TiltNoticeManifest;
  writeFileSync(join(root, 'manifest.json'), JSON.stringify(manifest));
  const archive = resolve(material.archive);
  const extracted = fixture(t);
  execFileSync('/usr/bin/tar', ['-xzf', archive, '-C', extracted, 'tilt']);
  const binary = join(extracted, 'tilt');
  assert.equal(readFileSync(binary).equals(readFileSync(resolve(material.binary))), true);
  readTiltNotices(binary, root);
  writeFileSync(join(root, 'changed-binary'), 'different binary');
  assert.throws(() => readTiltNotices(join(root, 'changed-binary'), root), /basis digest mismatch/);
  writeFileSync(join(root, required(required(manifest.packages[0]).texts[0]).file), 'changed text');
  assert.throws(() => readTiltNotices(binary, root), /basis digest mismatch/);
});
