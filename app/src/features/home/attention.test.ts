import { expect, it } from 'vitest';

import type { Facts, Server, Status } from '$lib/ipc';

import { attention } from './attention';

const server = { id: 'a', name: 'a' } as Server;
const status = (state: Status['state']): Status => ({
  state,
  error: null,
  host_key: null,
  retry_in: null,
});
const facts: Facts = {
  addresses: [],
  users: [],
  updates: 9,
  security: 1,
  reboot: true,
  failed_units: ['nginx.service'],
  certificates: [],
};

it('lists what needs somebody, and nothing about a server that is off', () => {
  const texts = attention(server, status('connected'), [], undefined, facts).map((a) => a.text);
  expect(texts).toEqual([
    'A service failed: nginx.service',
    '1 security update',
    'Restart needed to finish updates',
  ]);
  expect(attention(server, status('disconnected'), [], undefined, facts)).toEqual([]);
  expect(attention(server, status('failed'), [])[0]?.urgent).toBe(true);
  expect(
    attention(server, status('connected'), [], undefined, {
      ...facts,
      security: 0,
      reboot: false,
      failed_units: [],
      certificates: [],
    }),
  ).toEqual([]);
});
