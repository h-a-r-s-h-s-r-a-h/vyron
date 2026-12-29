/**
 * A pretend backend, so the interface can run in a plain browser: for interface tests and for
 * design work without building the desktop shell. It is loaded only when the build variable
 * VITE_IPC_MOCK is "1" and is left out of release builds.
 */
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';

import type { AppInfo } from './app';
import type { IpcErrorShape } from './errors';

type Handler = (args: Record<string, unknown>) => unknown;

const handlers: Record<string, Handler> = {
  app_info: (): AppInfo => ({ name: 'VYRON', version: '0.0.0-mock', os: 'linux' }),
};

export function installMockBackend(): void {
  mockWindows('main');
  mockIPC((command, args) => {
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
