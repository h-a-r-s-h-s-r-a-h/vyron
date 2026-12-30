import { describe, expect, it } from 'vitest';

import { backupName, entriesOf } from './databases';
import type { Database, FoundDatabase } from './ipc';

const found = (change: Partial<FoundDatabase>): FoundDatabase => ({
  engine: 'mysql',
  container: '',
  image: '',
  host: '127.0.0.1',
  port: 3306,
  ...change,
});
const saved = (change: Partial<Database>): Database => ({
  id: 'a',
  server: 's',
  name: 'Shop',
  engine: 'mysql',
  container: '',
  host: '127.0.0.1',
  port: 3306,
  login: { kind: 'system' },
  ...change,
});

describe('entriesOf', () => {
  it('needs a login for a service, but not for a container', () => {
    const [service, container, cache] = entriesOf({
      found: [found({}), found({ container: 'db' }), found({ engine: 'redis', port: 6379 })],
      saved: [],
    });
    expect([service?.ready, container?.ready, cache?.ready]).toEqual([false, true, false]);
    expect(container?.database.login.kind).toBe('container');
  });

  it('keeps a container apart from its address, which changes', () => {
    const entries = entriesOf({
      found: [found({ container: 'db', host: '172.17.0.5' })],
      saved: [saved({ container: 'db', host: '172.17.0.2' })],
    });
    expect(entries).toHaveLength(1);
    expect(entries[0]?.database).toMatchObject({ id: 'a', name: 'Shop', host: '172.17.0.5' });
  });

  it('shows saved ones that were not found', () => {
    const entries = entriesOf({ found: [], saved: [saved({ host: 'db.internal' })] });
    expect(entries[0]).toMatchObject({ found: undefined, ready: true });
  });
});

it('names a backup after its database and the day', () => {
  expect(backupName('my shop/2', new Date(2027, 0, 5))).toBe('my-shop-2-2027-01-05.sql.gz');
});
