import { expect, test } from 'vitest';
import { runComponent, runIdentity } from './run-path.ts';

test.each([false, true])('run identities round trip on the selected filesystem (%s)', windows => {
  const id = 'A:中文~::S';
  const name = runComponent(id, windows);
  expect(name).toBe(windows ? 'run-v1-~41~3a~e4~b8~ad~e6~96~87~7e~3a~3a~53' : id);
  expect(runIdentity(name, windows)).toBe(id);
  for (const bad of ['other', '::b', 'a::', 'a/::b', 'a::\\b', 'a::\0b']) {
    expect(runIdentity(runComponent(bad, windows), windows)).toBeNull();
  }
});

test('only canonical UTF-8 escapes are admitted', () => {
  for (const bad of ['~61', '~FF', '~ff', '~c0~80', '~1', '~', 'A', '%61']) {
    expect(runIdentity('run-v1-' + bad + '~3a~3ab', true)).toBeNull();
  }
});
