import { toasts } from '$lib/design';
import {
  type GitAccount,
  type GitEntry,
  type GitRemote,
  type GitStatus,
  type IpcError,
  type IpcErrorShape,
  serverCall,
  toIpcError,
} from '$lib/ipc';
import { baseName, isWithin } from '$lib/paths';

import { files } from './files.svelte';
import { layout } from './layout.svelte';
import type { Run } from './run.svelte';
import { runs } from './runs.svelte';
import { report, servers } from './servers.svelte';
import { preferences } from './settings.svelte';

export type GitRequest = { do: string; [field: string]: unknown };

export type GitView =
  'changes' | 'history' | 'branches' | 'tags' | 'stashes' | 'compare' | 'reflog' | 'blame';

/** A git action that talks to the host, and therefore needs an account. */
export interface NetworkAction {
  server: string;
  /** Where it runs; for a clone the folder that gets the new one. */
  path: string;
  /** The repository, as the user knows it. */
  name: string;
  /** "Pull", "Fetch"… */
  title: string;
  remote: GitRemote | null;
  branch: string | null;
  request: GitRequest;
  repo?: Repo;
  done?: () => void;
  /** Does the work instead of git, for example a deploy that pulls. */
  start?: (account: string | null) => void;
}

/** Moving a branch to another commit, which loses what is not committed. */
export interface Reset {
  repo: Repo;
  target: string;
  title: string;
  message: string;
}

/** Whether an account can be used for a remote. `undefined` when it can. */
export function unusable(account: GitAccount, remote: GitRemote | null): string | undefined {
  const host = account.host.split(':')[0];
  if (!remote?.host) return 'The repository has no remote host.';
  return remote.host === host ? undefined : `For ${account.host}, not for ${remote.host}`;
}

/** The repository around the folder that is open on a server. */
export class Repo {
  path = $state('');
  status = $state.raw<GitStatus | null>(null);
  error = $state.raw<IpcError>();
  /** The network action that runs now. */
  run = $state.raw<Run>();
  #request = 0;

  constructor(readonly server: string) {}

  get root(): string {
    return this.status?.root ?? this.path;
  }
  get name(): string {
    return baseName(this.root) || '/';
  }

  /** Looks at the repository of a folder. */
  async look(path = this.path): Promise<void> {
    const request = ++this.#request;
    // Leaving a repository hides it at once instead of showing it for another folder.
    if (this.status && !isWithin(path, this.status.root)) this.status = null;
    this.path = path;
    try {
      const status = await serverCall<GitStatus | null>(this.server, 'git', { do: 'status', path });
      if (request !== this.#request) return;
      this.status = status;
      this.error = undefined;
    } catch (thrown) {
      if (request !== this.#request) return;
      this.status = null;
      const error = toIpcError(thrown);
      // Folders that cannot be read already say so in the list of files.
      this.error = error.code.startsWith('git_') ? error : undefined;
    }
  }

  call<T>(request: GitRequest): Promise<T> {
    return serverCall<T>(this.server, 'git', { path: this.root, ...request });
  }

  /** Changes something. Shows what went wrong, or `done`. */
  async change(request: GitRequest, done?: string): Promise<boolean> {
    try {
      await this.call(request);
      if (done) toasts.ok(done);
      return true;
    } catch (thrown) {
      const error = toIpcError(thrown);
      if (error.code.startsWith('git_')) git.failed = { error, repo: this };
      else report(thrown);
      return false;
    } finally {
      await this.changed();
    }
  }

  /** Files may be different now. */
  async changed(): Promise<void> {
    await Promise.all([this.look(), files.pane(this.server).touched(files.pane(this.server).path)]);
  }

  #network(title: string, request: GitRequest, done?: () => void): void {
    const { status } = this;
    git.ask({
      server: this.server,
      path: this.root,
      name: this.name,
      title,
      remote: status?.remote ?? null,
      branch: status?.branch ?? null,
      request,
      repo: this,
      ...(done ? { done } : {}),
    });
  }

  pull(options: { mode?: 'fast_forward' | 'rebase'; stash?: boolean } = {}): void {
    const mode = options.mode ?? preferences.current?.pull_mode ?? 'fast_forward';
    const title = [
      'Pull',
      mode === 'rebase' ? 'with rebase' : '',
      options.stash ? 'and keep local changes' : '',
    ];
    this.#network(title.filter(Boolean).join(' '), { do: 'pull', mode, stash: !!options.stash });
  }
  fetch(done?: () => void): void {
    this.#network('Fetch', { do: 'fetch' }, done);
  }
  push(): void {
    this.#network('Push', { do: 'push' });
  }
  submodules(): void {
    this.#network('Update submodules', { do: 'submodules' });
  }

  resetToRemote(): void {
    const upstream = this.status?.upstream;
    if (!upstream) return;
    git.resetting = {
      repo: this,
      target: upstream,
      title: `Reset ${this.name} to ${upstream}?`,
      message:
        'All changes that are not committed are lost, and commits that exist only on this server disappear from the branch.',
    };
  }

  async undoPull(): Promise<void> {
    try {
      const entries = await this.call<GitEntry[]>({ do: 'reflog' });
      const [last, before] = entries;
      if (!last || !before || !/^(pull|merge|rebase)/.test(last.subject)) {
        toasts.info('The last change of this repository was not a pull.', {
          hint: 'The reflog shows every earlier state.',
        });
        return;
      }
      git.resetting = {
        repo: this,
        target: before.hash,
        title: `Undo the last pull of ${this.name}?`,
        message: `The branch goes back to ${before.hash}, where it was before “${last.subject}”. Changes that are not committed are lost.`,
      };
    } catch (thrown) {
      report(thrown);
    }
  }
}

/** Everything about git that is on the screen once: questions, dialogs, failures. */
class Git {
  #repos = new Map<string, Repo>();
  /** Waits for the choice of an account. */
  asking = $state.raw<NetworkAction>();
  failed = $state.raw<{ error: IpcErrorShape; repo?: Repo; action?: NetworkAction }>();
  resetting = $state.raw<Reset>();
  view = $state.raw<{ repo: Repo; view: GitView; file?: string }>();
  /** The folder that gets a clone. */
  cloning = $state.raw<{ server: string; folder: string }>();
  remoteOf = $state.raw<Repo>();

  repo(server: string): Repo {
    let repo = this.#repos.get(server);
    if (!repo) {
      repo = new Repo(server);
      this.#repos.set(server, repo);
    }
    return repo;
  }

  ask(action: NetworkAction): void {
    const project = this.#project(action);
    if (project && !project.ask_account) {
      void this.run(action, project.account);
      return;
    }
    this.asking = action;
  }

  show(repo: Repo, view: GitView, file?: string): void {
    this.view = { repo, view, ...(file === undefined ? {} : { file }) };
  }

  #project(action: NetworkAction) {
    return servers.projects.find(
      (project) => project.server === action.server && project.path === action.path,
    );
  }

  /**
   * The account to offer first: the one of the project,
   * else the last one used here, else one that fits.
   */
  preferred(action: NetworkAction): string | null {
    const last = servers.gitChoices.find(
      (choice) => choice.server === action.server && choice.path === action.path,
    );
    const fits = servers.gitAccounts.filter((account) => !unusable(account, action.remote));
    const own = this.#project(action)?.account;
    if (own && fits.some((account) => account.id === own)) return own;
    if (last && (last.account === null || fits.some((account) => account.id === last.account)))
      return last.account;
    return fits[0]?.id ?? null;
  }

  /** Runs the action with the chosen account; `null` is the server's own login. */
  async run(action: NetworkAction, account: string | null): Promise<void> {
    this.asking = undefined;
    if (action.start) {
      action.start(account);
      return;
    }
    const { repo, server, title, name, path } = action;
    const before = repo?.status?.head?.hash;
    const run = await runs.start(server, `${title} ${name}`, {
      kind: 'git',
      path,
      account,
      ...action.request,
    });
    if (repo) repo.run = run;
    else layout.openDock('output');
    await run.over;
    if (repo) repo.run = undefined;
    // The account is now the last one used for this repository.
    void servers.load();
    if (repo) await repo.changed();
    else files.touched(server, path);
    if (run.state === 'cancelled') return;
    if (run.error) {
      this.failed = { error: run.error, ...(repo ? { repo } : {}), action };
      return;
    }
    const head = repo?.status?.head;
    if (action.request.do === 'pull' && head)
      toasts.ok(
        head.hash === before ? `${name} is up to date.` : `${name} is now at ${head.short}.`,
        head.hash === before
          ? {}
          : { hint: head.subject, action: { label: 'Undo', run: () => void repo.undoPull() } },
      );
    else if (action.request.do === 'fetch' && repo?.status?.behind)
      toasts.info(`${repo.status.behind} new commits for ${name}.`, {
        action: { label: 'Show', run: () => this.show(repo, 'compare') },
      });
    else toasts.ok(`${title} finished for ${name}.`);
    action.done?.();
  }
}

export const git = new Git();
