import { toasts } from '$lib/design';
import { onCoreEvent, openLink, serverCall, type TunnelView } from '$lib/ipc';

import { report } from './servers.svelte';

/** The address of a tunnel on this computer. */
export const localAddress = (tunnel: TunnelView) =>
  tunnel.running && tunnel.route.kind !== 'remote' ? `127.0.0.1:${tunnel.running.port}` : undefined;

/** Tunnels of the connected servers. */
class Tunnels {
  #lists = $state.raw<Record<string, TunnelView[]>>({});

  list = (server: string) => this.#lists[server];

  start(): () => void {
    return onCoreEvent((event) => {
      if (event.event === 'tunnels') {
        if (this.#lists[event.server]) void this.read(event.server);
      } else if (event.event === 'tunnel_failed')
        toasts.error(`The tunnel ${event.name} could not start. ${event.error.message}`);
    });
  }

  async read(server: string): Promise<void> {
    try {
      const list = await serverCall<TunnelView[]>(server, 'tunnels', { do: 'list' });
      this.#lists = { ...this.#lists, [server]: list };
    } catch (thrown) {
      report(thrown);
    }
  }

  /** Runs a request and reads the list again. Returns whether it worked. */
  async change(server: string, request: { do: string; [field: string]: unknown }) {
    try {
      await serverCall(server, 'tunnels', request);
      return true;
    } catch (thrown) {
      report(thrown);
      return false;
    } finally {
      await this.read(server);
    }
  }

  /** Opens one that is not saved. Resolves to its port on this computer. */
  async open(server: string, name: string, host: string, port: number, web = false) {
    try {
      return await serverCall<number>(server, 'tunnels', { do: 'open', name, host, port, web });
    } catch (thrown) {
      report(thrown);
      return undefined;
    }
  }

  /** Shows a web page that only the server can reach. */
  async browse(server: string, name: string, host: string, port: number, secure = false) {
    const local = await this.open(server, name, host, port, true);
    if (local) await openLink(`${secure ? 'https' : 'http'}://127.0.0.1:${local}`);
  }
}

export const tunnels = new Tunnels();
