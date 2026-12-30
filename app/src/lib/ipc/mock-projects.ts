// Pretend projects: they run, fail on request, and remember their history.
import { appRequests, emit, mockAreas, mockProjects } from './mock-core';
import { mockFail } from './mock-fail';
import { mockCommands } from './mock-streams';
import type { Project, ProjectCommand, ProjectProposal, ProjectRun } from './types';

const button = (id: string, name: string, script: string, icon: string): ProjectCommand => ({
  id,
  name,
  script,
  icon,
  color: '',
  confirm: false,
  folder: '',
  timeout_seconds: 0,
  pull_first: false,
  follow: false,
});

const site = (server: string, path: string): Project => ({
  id: '',
  name: path.split('/').pop() ?? '',
  server,
  path,
  account: null,
  ask_account: true,
  branch: 'main',
  env_files: ['.env'],
  logs: ['storage/logs'],
  health: null,
  commands: [
    button('c1', 'Install', 'composer install --no-dev --optimize-autoloader', 'package'),
    button('c2', 'Migrate', 'php artisan migrate --force', 'database'),
    button('c3', 'Reload PHP', 'sudo systemctl reload php8.4-fpm', 'refresh'),
    { ...button('c4', 'Clear caches', 'php artisan optimize:clear', 'trash'), confirm: true },
    { ...button('c5', 'Logs', 'tail -F storage/logs/laravel.log', 'logs'), follow: true },
  ],
  restart: 'c3',
  pipeline: [
    { kind: 'pull', may_fail: false },
    { kind: 'command', id: 'c1', may_fail: false },
    { kind: 'command', id: 'c2', may_fail: false },
    { kind: 'command', id: 'c3', may_fail: false },
  ],
});

let history: (ProjectRun & { output: string[] })[] = [];
let commit = 1;
const hash = (n: number) => `${n}abcdef${'0'.repeat(33)}`;
/** The step that fails next. */
let failing: { step: string; code?: string } | undefined;
const asked: Record<string, unknown>[] = [];

mockProjects.last = () =>
  mockProjects.saved.flatMap((project) => {
    const run = history.find((entry) => entry.project === project.id);
    return run ? [run] : [];
  });

appRequests['save_project'] = ({ project }) => {
  const edited = project as Project;
  if (!edited.commands.some((command) => command.id === edited.restart))
    mockFail('invalid_input', 'Choose which command restarts the project.');
  const empty = edited.commands.find((command) => !command.script.trim());
  if (empty) mockFail('invalid_input', `Enter what "${empty.name}" should run.`);
  const saved = { ...edited, id: edited.id || `p${mockProjects.saved.length + 1}` };
  mockProjects.saved = edited.id
    ? mockProjects.saved.map((entry) => (entry.id === edited.id ? saved : entry))
    : [...mockProjects.saved, saved];
  return saved.id;
};
appRequests['delete_project'] = ({ id }) => {
  mockProjects.saved = mockProjects.saved.filter((project) => project.id !== id);
};

mockAreas['projects'] = {
  detect: ({ path }, { id }): ProjectProposal[] => {
    if (path === '/nowhere') mockFail('remote', 'Look for a project failed.', 'It is not there.');
    const laravel = site(id, path as string);
    return [
      { stack: 'Laravel', project: laravel },
      {
        stack: 'Empty project',
        project: {
          ...laravel,
          commands: [button('c1', 'Restart', '', 'refresh')],
          restart: 'c1',
          pipeline: [{ kind: 'command', id: 'c1', may_fail: false }],
        },
      },
    ];
  },
  runs: ({ project }) => {
    const runs = history.filter((run) => run.project === project);
    return { runs, rollback: runs.length ? hash(commit - 1) : null };
  },
  run_output: ({ id }) => history.find((run) => run.id === id)?.output ?? null,
  clear_runs: () => {
    history = history.map((run) => ({ ...run, has_output: false }));
  },
  check_env: () => ({ example: '/home/deploy/site/.env.example', missing: ['QUEUE'], extra: [] }),
};

mockCommands['project'] = (server, request, { send, end }) => {
  asked.push(request);
  const project = mockProjects.saved.find((entry) => entry.id === request['project']) as Project;
  const what = request['do'] as ProjectRun['kind'];
  const command = project.commands.find((entry) => entry.id === request['id']);
  const nameOf = (id: string) => project.commands.find((entry) => entry.id === id)?.name ?? '';
  const pipeline = project.pipeline.map((step) =>
    step.kind === 'command' ? nameOf(step.id) : step.kind === 'pull' ? 'Pull' : 'Health check',
  );
  const names =
    what === 'command'
      ? [...(command?.pull_first ? ['Pull'] : []), command?.name ?? '']
      : what === 'rollback'
        ? [`Go back to ${hash(commit - 1).slice(0, 7)}`, ...pipeline.slice(1)]
        : pipeline;
  if (command?.follow) {
    send('[2026-12-30 10:00:00] production.INFO: Order 4711 paid\r\n');
    return () => end({ error: { code: 'cancelled', message: 'Cancelled.' } });
  }
  const run: ProjectRun & { output: string[] } = {
    id: 0,
    project: project.id,
    server,
    kind: what,
    title: { deploy: 'Deploy', rollback: 'Roll back', command: command?.name ?? '' }[what],
    user: 'deploy',
    time: Math.floor(Date.now() / 1000),
    millis: 0,
    state: 'running',
    before: hash(commit),
    after: null,
    steps: names.map((name) => ({ name, state: 'waiting', millis: 0, exit: null, message: null })),
    has_output: true,
    output: [],
  };
  let index = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const tell = () => emit({ event: 'run', run: structuredClone(run) });
  const finish = (state: ProjectRun['state']) => {
    clearTimeout(timer);
    if (state === 'done' && names[0] === 'Pull') commit += 1;
    Object.assign(run, { state, after: hash(commit), id: history.length + 1, millis: 4200 });
    history = [run, ...history];
    tell();
  };
  const step = () => {
    const current = run.steps[index];
    if (!current) {
      finish('done');
      end({ exit: 0 });
      return;
    }
    current.state = 'running';
    tell();
    if (names.length > 1) send(`\x1b[1;35m${current.name}\x1b[0m\r\n`);
    timer = setTimeout(() => {
      const fails = failing?.step === current.name ? failing : undefined;
      const text = fails ? '\x1b[31mIt did not work.\x1b[0m\r\n' : `${current.name} is ready.\r\n`;
      send(text);
      run.output.push(text);
      Object.assign(current, {
        state: fails ? 'failed' : 'done',
        millis: 1400,
        exit: fails ? 1 : 0,
      });
      if (fails) {
        failing = undefined;
        finish('failed');
        end(
          fails.code
            ? { error: { code: fails.code, message: 'The git host refused this account.' } }
            : { exit: 1 },
        );
        return;
      }
      index += 1;
      step();
    }, 60);
  };
  step();
  return () => {
    const current = run.steps[index];
    if (current) current.state = 'cancelled';
    finish('cancelled');
    end({ error: { code: 'cancelled', message: 'Cancelled.' } });
  };
};

Object.assign(window, {
  projectRequests: asked,
  /** The next run fails in this step. */
  projectFailsIn: (step: string, code?: string) => (failing = code ? { step, code } : { step }),
});
