import { toasts } from '$lib/design';
import {
  type Facts,
  type IpcError,
  type MetricHistory,
  type MetricPoint,
  notifyInBackground,
  onCoreEvent,
  type Sample,
  serverCall,
  type Spike,
  toIpcError,
} from '$lib/ipc';
import { spikeTitle } from '$lib/metrics';

import { layout } from './layout.svelte';
import { servers } from './servers.svelte';
import { session } from './session.svelte';
import { preferences } from './settings.svelte';

/** As long as the core remembers. */
const KEEP = 30 * 60;

/** Live values of the connected servers. Reading pauses while the window is hidden. */
const FACTS_AGAIN = 6 * 60 * 60 * 1000;

class Metrics {
  #samples = $state.raw<Record<string, Sample>>({});
  #points = $state.raw<Record<string, MetricPoint[]>>({});
  /** Updates and certificates change slowly, but the app may stay open for weeks. */
  #again = new Map<string, ReturnType<typeof setTimeout>>();
  #facts = $state.raw<Record<string, Facts>>({});
  #errors = $state.raw<Record<string, IpcError>>({});
  /** The server whose values are on screen; read more often than the others. */
  watched = $state<string>();
  /** Grows when a spike begins or ends, so that lists are read again. */
  changes = $state(0);

  #asked = new Map<string, number>();
  #busy = new Set<string>();
  #told = new Set<number>();

  sample = (server: string) => this.#samples[server];
  points = (server: string) => this.#points[server] ?? [];
  facts = (server: string) => this.#facts[server];
  error = (server: string) => this.#errors[server];

  start(): () => void {
    const timer = setInterval(() => this.#tick(), 500);
    const stop = onCoreEvent((event) => {
      if (event.event === 'spike') this.#tell(event.spike);
      if (event.event === 'status' && event.status.state !== 'connected') {
        // The next connection asks for everything again.
        this.#asked.delete(event.server);
        this.#facts = without(this.#facts, event.server);
        this.#errors = without(this.#errors, event.server);
      }
    });
    return () => {
      clearInterval(timer);
      stop();
    };
  }

  #tick(): void {
    if (document.hidden || session.status !== 'open') return;
    const settings = preferences.current;
    for (const { id } of servers.connected) {
      if (servers.probe(id)?.system !== 'Linux' || this.#busy.has(id) || this.#errors[id]) continue;
      const last = this.#asked.get(id);
      if (last === undefined) void this.loadFacts(id);
      const seconds =
        this.watched === id ? (settings?.metrics_interval ?? 2) : (settings?.fleet_interval ?? 15);
      // The timer is not exact; without this a sample would come half a second late each time.
      if (last === undefined || Date.now() - last >= seconds * 1000 - 100) void this.read(id);
    }
  }

  async read(server: string): Promise<void> {
    const first = !this.#asked.has(server);
    this.#asked.set(server, Date.now());
    this.#busy.add(server);
    try {
      if (first) {
        const history = await serverCall<MetricHistory>(server, 'metrics', { do: 'history' });
        this.#points = { ...this.#points, [server]: history.points };
      }
      const sample = await serverCall<Sample | null>(server, 'metrics', { do: 'sample' });
      if (!sample) return;
      this.#samples = { ...this.#samples, [server]: sample };
      const { time, cpu, memory, read, written, received, sent } = sample;
      const point = {
        time,
        cpu: cpu.total,
        memory: memory.percent,
        read,
        written,
        received,
        sent,
      };
      const kept = this.points(server).filter((entry) => entry.time > time - KEEP);
      this.#points = { ...this.#points, [server]: [...kept, point] };
    } catch (thrown) {
      const error = toIpcError(thrown);
      // A lost connection repairs itself; only a server without values is not asked again.
      if (error.code === 'not_supported') this.#errors = { ...this.#errors, [server]: error };
    } finally {
      this.#busy.delete(server);
    }
  }

  async loadFacts(server: string): Promise<void> {
    try {
      const facts = await serverCall<Facts>(server, 'metrics', { do: 'facts' });
      this.#facts = { ...this.#facts, [server]: facts };
      clearTimeout(this.#again.get(server));
      this.#again.set(
        server,
        setTimeout(() => {
          if (servers.status(server).state === 'connected') void this.loadFacts(server);
        }, FACTS_AGAIN),
      );
    } catch {
      // The Overview shows what is known.
    }
  }

  #tell(spike: Spike): void {
    this.changes += 1;
    const server = servers.get(spike.server);
    const over = spike.seconds !== null && spike.metric !== 'killed';
    if (!server || server.mute_alerts || over) return;
    // Once when it begins, and once more when it becomes critical.
    const key = spike.level === 'critical' ? -spike.id : spike.id;
    if (this.#told.has(key)) return;
    this.#told.add(key);
    const title = spikeTitle(spike);
    toasts.warn(`${title} on ${server.name}.`, {
      action: { label: 'Show', run: () => layout.openServer(server.id, 'overview') },
    });
    const named = preferences.current?.notification_names !== false;
    void notifyInBackground(named ? server.name : 'A server', title);
  }
}

function without<T>(record: Record<string, T>, key: string): Record<string, T> {
  return Object.fromEntries(Object.entries(record).filter(([id]) => id !== key));
}

export const metrics = new Metrics();
