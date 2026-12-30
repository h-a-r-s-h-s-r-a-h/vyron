import { expect, test } from 'vitest';

import { looksSecret, placeholders } from './snippets';

test('placeholders are found once, and other braces are left alone', () => {
  const script = `cd {{app}} && x {{ mode=a=b }} {{app}} {{}} {{1a}}\ndocker ps --format '{{.Names}}'`;
  expect(placeholders(script)).toEqual([
    { name: 'app', fallback: undefined },
    { name: 'mode', fallback: 'a=b' },
  ]);
  expect(looksSecret('DB_PASSWORD')).toBe(true);
  expect(looksSecret('folder')).toBe(false);
});
