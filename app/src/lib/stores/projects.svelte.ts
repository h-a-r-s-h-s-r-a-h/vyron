import { toasts } from '$lib/design';
import {
  type GitStatus,
  notifyInBackground,
  type Project,
  type ProjectCommand,
  type ProjectProposal,
  type ProjectRun,
  serverCall,
} from '$lib/ipc';

import { commands } from './commands.svelte';
import { files } from './files.svelte';
import { git, Repo } from './git.svelte';
import { layout } from './layout.svelte';
import type { Run } from './run.svelte';
import { runs } from './runs.svelte';
import { report, servers } from './servers.svelte';
import { preferences } from './settings.svelte';

/** Runs that take longer tell when they are over. */
const LONG = 10_000;

/** What can be started. */
export type Action =
  { do: 'deploy' } | { do: 'command'; id: string } | { do: 'rollback'; run?: number };

/** A path of a project: relative ones start in its folder. */
export const placeOf = (project: Project, path: string) =>
  path.startsWith('/') ? path : `${project.path.replace(/\/+$/, '')}/${path}`;

export const shortCommit = (hash: string) => hash.slice(0, 7);

class Projects {
  /** The project dialog: a saved project, or proposals for a folder. */
  editing = $state.raw<ProjectProposal[]>();
  /** A command that wants a confirmation. */
  confirming = $state.raw<{ project: Project; command: ProjectCommand }>();
  rollingBack = $state.raw<{ project: Project; commit: string; run?: number }>();
  history = $state.raw<Project>();
  deleting = $state.raw<Project>();
  /** What runs now, by project. */
  #running = $state.raw<Record<string, Run>>({});

  on(server: string): Project[] {
    return servers.projects.filter((project) => project.server === server);
  }

  /** The project that has this env file. */
  ofEnv(server: string, path: string): Project | undefined {
    return this.on(server).find((project) =>
      project.env_files.some((file) => placeOf(project, file) === path),
    );
  }

  running(project: Project): Run | undefined {
    return this.#running[project.id];
  }

  /** Looks at a folder and offers a project for it. */
  async look(server: string, folder: string): Promise<void> {
    this.editing = await serverCall<ProjectProposal[]>(server, 'projects', {
      do: 'detect',
      path: folder,
    });
  }

  /** The same from a menu, where nothing else can show a failure. */
  async propose(server: string, folder: string): Promise<void> {
    try {
      await this.look(server, folder);
    } catch (thrown) {
      report(thrown);
    }
  }

  edit(project: Project): void {
    this.editing = [{ stack: '', project }];
  }

  async editEnv(project: Project, file = project.env_files[0]): Promise<void> {
    if (!file) return;
    layout.openServer(project.server, 'files');
    const path = placeOf(project, file);
    const pane = files.pane(project.server);
    await pane.open(path.replace(/\/[^/]*$/, '') || '/');
    await pane.openDocument(path);
  }

  deploy(project: Project): void {
    const pulls = project.pipeline.some((step) => step.kind === 'pull');
    void this.#begin(project, 'Deploy', { do: 'deploy' }, pulls);
  }

  command(project: Project, command: ProjectCommand, confirmed = false): void {
    if (command.confirm && !confirmed) {
      this.confirming = { project, command };
      return;
    }
    const action: Action = { do: 'command', id: command.id };
    void this.#begin(project, command.name, action, command.pull_first);
  }

  restart(project: Project): void {
    const command = project.commands.find((entry) => entry.id === project.restart);
    // The button that offered it already asked.
    if (command) this.command(project, command, true);
  }

  rollBack(project: Project, run?: number): void {
    void this.#begin(
      project,
      'Roll back',
      { do: 'rollback', ...(run === undefined ? {} : { run }) },
      false,
    );
  }

  /** Asks for the git account first when something is pulled. */
  async #begin(project: Project, title: string, action: Action, pulls: boolean): Promise<void> {
    if (!pulls) {
      await this.#run(project, title, action, null);
      return;
    }
    let status: GitStatus | null;
    try {
      status = await serverCall<GitStatus | null>(project.server, 'git', {
        do: 'status',
        path: project.path,
      });
    } catch (thrown) {
      report(thrown);
      return;
    }
    git.ask({
      server: project.server,
      path: project.path,
      name: project.name,
      title,
      remote: status?.remote ?? null,
      branch: status?.branch ?? null,
      request: { do: 'pull' },
      start: (account) => void this.#run(project, title, action, account),
    });
  }

  async #run(
    project: Project,
    title: string,
    action: Action,
    account: string | null,
  ): Promise<void> {
    const run = await runs.start(project.server, `${title}, ${project.name}`, {
      kind: 'project',
      project: project.id,
      account,
      ...action,
    });
    const follows =
      action.do === 'command' && project.commands.some((c) => c.id === action.id && c.follow);
    layout.openDock('output');
    if (follows) return;
    if (!this.#running[project.id]) this.#running = { ...this.#running, [project.id]: run };
    await run.over;
    if (this.#running[project.id] === run) {
      this.#running = Object.fromEntries(
        Object.entries(this.#running).filter(([id]) => id !== project.id),
      );
    }
    // The account is now the last one used here, and files may be different.
    void servers.load();
    files.touched(project.server, project.path);
    await this.#tell(project, title, action, run);
  }

  async #tell(project: Project, title: string, action: Action, run: Run): Promise<void> {
    if (run.state === 'cancelled') return;
    const show = {
      label: 'Show output',
      run: () => {
        runs.show(run);
        layout.openDock('output');
      },
    };
    const good = run.state === 'done';
    const text = good
      ? `${title} finished for ${project.name}.`
      : `${title} failed for ${project.name}.`;
    if (Date.now() - run.started > LONG)
      void notifyInBackground(
        good ? `${title} finished` : `${title} failed`,
        preferences.current?.notification_names === false ? 'A project' : project.name,
      );
    if (good) {
      toasts.ok(text);
      return;
    }
    if (run.error?.code.startsWith('git_')) {
      const repo = new Repo(project.server);
      await repo.look(project.path);
      git.failed = {
        error: run.error,
        repo,
        action: {
          server: project.server,
          path: project.path,
          name: project.name,
          title,
          remote: repo.status?.remote ?? null,
          branch: repo.status?.branch ?? null,
          request: { do: 'pull' },
          repo,
          start: (account) => void this.#run(project, title, action, account),
        },
      };
      return;
    }
    const hint = run.error?.hint;
    toasts.error(text, { ...(hint ? { hint } : {}), action: show });
  }

  /** The last run of a project, also while it runs. */
  last(project: Project): ProjectRun | undefined {
    return servers.runs[project.id];
  }

  /** Every button of every project, for the command palette. Call inside `$effect`. */
  registerCommands(): () => void {
    return commands.register(
      servers.projects.flatMap((project) => {
        const where = servers.get(project.server)?.name ?? '';
        const entry = (id: string, title: string, run: () => void) => ({
          id: `project.${project.id}.${id}`,
          title: `${project.name}: ${title}`,
          group: 'Project',
          keywords: where,
          run,
        });
        return [
          entry('open', `open on ${where}`, () => layout.openServer(project.server, 'projects')),
          ...(project.pipeline.length
            ? [entry('deploy', 'Deploy', () => this.deploy(project))]
            : []),
          ...project.commands.map((command) =>
            entry(command.id, command.name, () => this.command(project, command)),
          ),
          entry('env', 'Edit the env file', () => void this.editEnv(project)),
        ];
      }),
    );
  }
}

export const projects = new Projects();
