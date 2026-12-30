import type { Database, DatabaseEngine, DatabaseList, FoundDatabase } from '$lib/ipc';

export const ENGINE_NAMES: Record<DatabaseEngine, string> = {
  mysql: 'MySQL or MariaDB',
  postgres: 'PostgreSQL',
  mongo: 'MongoDB',
  redis: 'Redis',
};

export const ENGINE_PORTS: Record<DatabaseEngine, number> = {
  mysql: 3306,
  postgres: 5432,
  mongo: 27017,
  redis: 6379,
};

/** Adminer, info and backups; the other engines only get a tunnel. */
export const isFull = (engine: DatabaseEngine) => engine === 'mysql' || engine === 'postgres';

export interface Entry {
  key: string;
  found: FoundDatabase | undefined;
  /** With the login, when there is one to try. */
  database: Database;
  /** False until the user has said how to log in. */
  ready: boolean;
}

/** An address of a container changes when it starts again, so its name decides. */
const keyOf = (entry: FoundDatabase | Database) =>
  entry.container
    ? `${entry.engine} ${entry.container}`
    : `${entry.engine} ${entry.host.replace('localhost', '127.0.0.1')}:${entry.port}`;

/** Puts what was found together with what is saved. */
export function entriesOf({ found, saved }: Pick<DatabaseList, 'found' | 'saved'>): Entry[] {
  const left = [...saved];
  const all = found.map((entry): Entry => {
    const key = keyOf(entry);
    const index = left.findIndex((database) => keyOf(database) === key);
    const known = index < 0 ? undefined : left.splice(index, 1)[0];
    const { engine, container, host, port } = entry;
    return {
      key,
      found: entry,
      database: known
        ? { ...known, host, port }
        : {
            id: '',
            server: '',
            name: container || ENGINE_NAMES[engine],
            engine,
            container,
            host,
            port,
            login: container
              ? { kind: 'container' }
              : { kind: 'password', username: '', password: null },
          },
      ready: Boolean(known) || Boolean(container) || !isFull(engine),
    };
  });
  return [
    ...all,
    ...left.map((database): Entry => ({
      key: keyOf(database),
      found: undefined,
      database,
      ready: true,
    })),
  ];
}

/** `shop-2027-01-31.sql.gz`, without characters that a file name cannot have. */
export const backupName = (name: string, now = new Date()) =>
  `${name.replace(/[^\p{L}\p{N}._-]+/gu, '-')}-${now.toLocaleDateString('sv')}.sql.gz`;
