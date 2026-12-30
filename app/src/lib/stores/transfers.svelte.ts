import { toasts } from '$lib/design';
import {
  appCall,
  type Conflict,
  type CoreEvent,
  notifyInBackground,
  onCoreEvent,
  serverCall,
  type Transfer,
} from '$lib/ipc';
import { parentOf } from '$lib/paths';

import { files } from './files.svelte';
import { layout } from './layout.svelte';
import { report } from './servers.svelte';

const isOver = (transfer: Transfer) => !['waiting', 'running'].includes(transfer.state);

/** Uploads and downloads. The core does the work; this follows it. */
class Transfers {
  #byId = $state<Record<number, Transfer>>({});
  conflicts = $state<Conflict[]>([]);

  readonly list = $derived(Object.values(this.#byId).sort((a, b) => b.id - a.id));
  readonly active = $derived(this.list.filter((transfer) => !isOver(transfer)).length);

  start(): () => void {
    void this.#load();
    return onCoreEvent((event) => this.#handle(event));
  }

  async #load(): Promise<void> {
    try {
      const all = await appCall<Transfer[]>({ do: 'transfers' });
      this.#byId = Object.fromEntries(all.map((transfer) => [transfer.id, transfer]));
    } catch (thrown) {
      report(thrown);
    }
  }

  #handle(event: CoreEvent): void {
    if (event.event === 'conflict') this.conflicts = [...this.conflicts, event.conflict];
    if (event.event === 'conflict_closed')
      this.conflicts = this.conflicts.filter((conflict) => conflict.id !== event.id);
    if (event.event !== 'transfer') return;
    const { transfer } = event;
    const before = this.#byId[transfer.id];
    this.#byId[transfer.id] = transfer;
    if (isOver(transfer) && !(before && isOver(before))) this.#finished(transfer);
  }

  #finished(transfer: Transfer): void {
    if (transfer.direction === 'upload') files.touched(transfer.server, transfer.to);
    if (transfer.direction === 'fetch') files.touched(transfer.server, parentOf(transfer.to));
    if (transfer.state === 'cancelled') return;
    const word = { upload: 'uploaded', download: 'downloaded', fetch: 'fetched' }[
      transfer.direction
    ];
    if (transfer.state === 'done') {
      toasts.ok(`${transfer.name} ${word}.`);
      void notifyInBackground('Transfer finished', `${transfer.name} (${transfer.server_name})`);
    } else {
      toasts.error(`${transfer.name} was not ${word}.`, {
        hint: transfer.error?.message ?? '',
        action: { label: 'Show', run: () => layout.openDock('transfers') },
      });
      void notifyInBackground('Transfer failed', `${transfer.name} (${transfer.server_name})`);
    }
  }

  async #begin(server: string, request: { do: string; [field: string]: unknown }): Promise<void> {
    try {
      await serverCall<number>(server, 'transfers', request);
      layout.openDock('transfers');
    } catch (thrown) {
      report(thrown);
    }
  }

  upload = (server: string, paths: string[], to: string, root: boolean) =>
    this.#begin(server, { do: 'upload', files: paths, to, root });

  download = (server: string, paths: string[], to: string, root: boolean) =>
    this.#begin(server, { do: 'download', paths, to, root });

  fetch = (server: string, url: string, to: string, root: boolean) =>
    this.#begin(server, { do: 'fetch', url, to, root });

  retry = (transfer: Transfer) => this.#begin(transfer.server, { do: 'retry', id: transfer.id });

  async cancel(id: number): Promise<void> {
    await appCall({ do: 'cancel_transfer', id }).catch(report);
  }

  async clear(): Promise<void> {
    await appCall({ do: 'clear_transfers' }).catch(report);
    this.#byId = Object.fromEntries(
      Object.entries(this.#byId).filter(([, transfer]) => !isOver(transfer)),
    );
  }

  async resolve(id: number, choice: 'replace' | 'newer' | 'skip' | 'keep_both', all: boolean) {
    this.conflicts = this.conflicts.filter((conflict) => conflict.id !== id);
    await appCall({ do: 'resolve', id, choice, all }).catch(report);
  }
}

export const transfers = new Transfers();
