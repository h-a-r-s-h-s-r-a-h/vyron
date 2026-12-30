/**
 * A pretend backend, so the interface can run in a plain browser: for interface tests and for
 * design work without building the desktop shell. It is loaded only when the build variable
 * VITE_IPC_MOCK is "1" and is left out of release builds.
 */
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';

import type { AppInfo } from './app';
import type { IpcErrorShape } from './errors';
import { mockCore, mockListen } from './mock-core';
import { mockAdminer } from './mock-databases';
import './mock-docker';
import './mock-git';
import { mockAlerts } from './mock-metrics';
import './mock-projects';
import './mock-services';
import './mock-system';
import './mock-tools';
import { mockStreams } from './mock-streams';
import type { Settings } from './settings';
import type { VaultInfo, VaultStatus } from './vault';

type Handler = (args: Record<string, unknown>) => unknown;

const fail = (code: string, message: string): never => {
  const error: IpcErrorShape = { code, message };
  throw error;
};

// Tests choose the starting point in the address: ?vault=missing|locked|open&keychain=no
const start = new URLSearchParams(location.search);
const vault = {
  status: (start.get('vault') ?? 'open') as VaultStatus,
  password: start.get('vault') === 'locked' ? 'mock password' : null,
} as { status: VaultStatus; password: string | null };

let settings: Settings = {
  terminal_font: 'JetBrains Mono',
  terminal_font_size: 13,
  scrollback: 10000,
  paste_preview: true,
  bell_notifications: false,
  notification_names: true,
  editor_font_size: 13,
  editor_word_wrap: false,
  metrics_interval: 2,
  fleet_interval: 15,
  alerts: mockAlerts,
  pull_mode: 'fast_forward',
  check_git_accounts: true,
  keep_run_output: 50,
  use_trash: true,
  confirmations: 'standard',
  auto_lock_minutes: 15,
  lock_on_sleep: true,
  verify_transfers: false,
  transfer_exclude: ['node_modules', '.git', 'vendor', '.DS_Store'],
  tour: start.has('tour'),
};

function checkPassword(given: unknown) {
  if (vault.password !== null && given !== vault.password)
    fail('wrong_password', 'The password is not correct.');
}

const handlers: Record<string, Handler> = {
  vault_status: (): VaultInfo => ({ status: vault.status, app_lock: vault.password !== null }),
  vault_create: ({ password }) => {
    if (password === null && start.get('keychain') === 'no')
      fail('keychain_unavailable', 'The system keychain is not available.');
    vault.password = password as string | null;
    vault.status = 'open';
  },
  vault_unlock: ({ password }) => {
    checkPassword(password);
    vault.status = 'open';
    return start.get('recovered') === 'yes';
  },
  vault_lock: () => {
    vault.status = 'locked';
  },
  vault_set_password: ({ current, password }) => {
    checkPassword(current);
    vault.password = password as string;
  },
  vault_remove_password: ({ current }) => {
    checkPassword(current);
    vault.password = null;
  },
  user_input: () => undefined,
  settings_get: () => settings,
  settings_set: (args) => {
    settings = args['settings'] as Settings;
  },
  app_info: (): AppInfo => ({
    name: 'VYRON',
    version: '0.0.0-mock',
    os: 'linux',
    updates: start.has('updates'),
  }),
  update_check: () => ({ version: '9.0.0', notes: 'Faster <b>copies</b>.' }),
  update_install: () => fail('internal', 'The update could not be verified.'),
};

// What the system would do: dialogs answer at once, links are only noted.
const links: string[] = [];
Object.assign(window, { openedLinks: links });
handlers['plugin:opener|open_url'] = ({ url }) => void links.push(url as string);
handlers['plugin:dialog|open'] = () => '/home/user/chosen.sql.gz';
handlers['plugin:dialog|save'] = ({ options }) =>
  `/home/user/${(options as { defaultPath: string }).defaultPath}`;

handlers['adminer_open'] = ({ id }) => mockAdminer(id as number);

handlers['core_call'] = (args) =>
  mockCore(
    args['area'] as string,
    args['server'] as string | null,
    args['request'] as { do: string },
  );

Object.assign(handlers, mockStreams);

export function installMockBackend(): void {
  mockWindows('main');
  mockIPC((command, args) => {
    if (command === 'plugin:event|listen') return mockListen(args as Record<string, unknown>);
    if (command.startsWith('plugin:event|')) return 0;
    const handler = handlers[command];
    if (!handler) {
      const error: IpcErrorShape = {
        code: 'internal',
        message: `The pretend backend has no answer for "${command}".`,
      };
      throw error;
    }
    return handler((args ?? {}) as Record<string, unknown>);
  });
}
