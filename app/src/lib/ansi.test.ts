import { expect, test } from 'vitest';

import { plainText } from './ansi';

test('colours and overwritten progress disappear', () => {
  const output =
    '\x1b]0;title\x07\x1b[1;32mok\x1b[0m\r\nReceiving: 10%\rReceiving: 100%\r\n\x1b[?25ldone\r\n';
  expect(plainText(output)).toBe('ok\nReceiving: 100%\ndone');
});
