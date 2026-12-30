import type { Probe, Server } from '$lib/ipc';

import type { Ask } from '../workspace/ask';

/** What every part of “More” is given. */
export interface PartProps {
  server: Server;
  probe: Probe;
  isRoot: boolean;
  /** Changes are possible: sudo works here, and the server is not read-only. */
  mayAct: boolean;
  ask: Ask;
}
