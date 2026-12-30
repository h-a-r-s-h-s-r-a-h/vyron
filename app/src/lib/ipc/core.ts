import { listen } from '@tauri-apps/api/event';

import { call } from './call';
import type { IpcErrorShape } from './errors';
import type { CoreEvent } from './types';

/** A request about saved data. `request.do` names the action (see `core/app.rs`). */
export const appCall = <T = null>(request: { do: string; [field: string]: unknown }) =>
  call<T>('core_call', { area: 'app', server: null, request });

/** A request about one server. `area` is the feature that answers it. */
export const serverCall = <T = null>(
  server: string,
  area: string,
  request: { do: string; [field: string]: unknown },
) => call<T>('core_call', { area, server, request });

/** Calls back for every event of the core. Returns the function that stops it. */
export function onCoreEvent(callback: (event: CoreEvent) => void): () => void {
  const stop = listen<CoreEvent>('core-event', (message) => callback(message.payload));
  return () => void stop.then((unlisten) => unlisten());
}

export type { IpcErrorShape };
