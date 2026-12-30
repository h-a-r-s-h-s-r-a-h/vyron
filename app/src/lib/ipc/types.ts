// Shapes of the core. Secrets never arrive here: `true` stands for one that is saved, and
// sending `true` back keeps it.
import type { ConnectionState } from '$lib/design';

import type { IpcErrorShape } from './errors';

export type SecretField = string | true | null;

export type Auth =
  | { kind: 'password'; password: SecretField }
  | { kind: 'key'; private_key: SecretField; passphrase: SecretField }
  | { kind: 'agent' }
  | { kind: 'interactive' };

export type Login =
  { kind: 'own'; username: string; auth: Auth } | { kind: 'identity'; id: string };

export type Sudo =
  | { kind: 'none' }
  | { kind: 'passwordless' }
  | { kind: 'ask' }
  | { kind: 'saved'; password: SecretField };

export interface Server {
  id: string;
  name: string;
  host: string;
  port: number;
  login: Login;
  group: string;
  tags: string[];
  color: string;
  production: boolean;
  read_only: boolean;
  mute_alerts: boolean;
  start_folder: string;
  jump: string | null;
  sudo: Sudo;
  shell: string;
  terminal_command: string;
  container_command: string;
  keepalive_seconds: number;
  legacy_algorithms: boolean;
  notes: string;
  bookmarks: string[];
  /** Values for the placeholders of snippets. */
  variables: Variable[];
}

export interface Identity {
  id: string;
  label: string;
  username: string;
  auth: Auth;
}

export interface HostKey {
  host: string;
  port: number;
  algorithm: string;
  fingerprint: string;
  key: string;
  trusted_fingerprint: string | null;
}

export interface Status {
  state: ConnectionState;
  error: IpcErrorShape | null;
  host_key: HostKey | null;
  retry_in: number | null;
}

export interface Probe {
  system: string;
  kernel: string;
  arch: string;
  os: string;
  os_id: string;
  hostname: string;
  cpus: number;
  cpu_model: string;
  user: string;
  uid: number;
  home: string;
  shell: string;
  tools: string[];
  docker_direct: boolean;
  sudo_passwordless: boolean;
}

export interface Prompt {
  text: string;
  echo: boolean;
}

export interface Question {
  id: number;
  server: string;
  title: string;
  prompts: Prompt[];
}

export type GitAuth =
  | { kind: 'token'; token: SecretField }
  | { kind: 'key'; private_key: SecretField; passphrase: SecretField };

export interface GitAccount {
  id: string;
  label: string;
  host: string;
  username: string;
  auth: GitAuth;
  /** What the host said about the token. */
  login: string | null;
  avatar: string | null;
}

/** The account last used for a repository; `null` is the server's own login. */
export interface GitChoice {
  server: string;
  path: string;
  account: string | null;
}

export interface GitRemote {
  url: string;
  host: string | null;
  has_password: boolean;
}

export interface GitCommit {
  hash: string;
  short: string;
  author: string;
  time: number;
  refs: string;
  subject: string;
}

export interface GitFile {
  path: string;
  from: string | null;
  /** Two letters of git; `??` is a new file. */
  state: string;
  conflict: boolean;
}

export interface GitStatus {
  root: string;
  branch: string | null;
  head: GitCommit | null;
  described: string;
  upstream: string | null;
  ahead: number;
  behind: number;
  files: GitFile[];
  remote: GitRemote | null;
  stashes: number;
  unfinished: string | null;
}

export interface GitBranch {
  name: string;
  remote: boolean;
  current: boolean;
  upstream: string;
  track: string;
  time: number;
  subject: string;
}

export interface GitTag {
  name: string;
  time: number;
  subject: string;
}

/** A stash, or a line of the reflog. */
export interface GitEntry {
  name: string;
  hash: string;
  time: number;
  subject: string;
}

export interface GitBlame {
  short: string;
  author: string;
  time: number;
  text: string;
}

export interface GitDifference {
  commits: GitCommit[];
  files: string;
}

/** A button of a project; see `store/project.rs`. */
export interface ProjectCommand {
  id: string;
  name: string;
  script: string;
  icon: string;
  color: string;
  confirm: boolean;
  folder: string;
  timeout_seconds: number;
  pull_first: boolean;
  follow: boolean;
}

export type ProjectStep = { may_fail: boolean } & (
  { kind: 'pull' } | { kind: 'command'; id: string } | { kind: 'health' }
);

export interface ProjectHealth {
  url: string;
  status: number;
  text: string;
  wait_seconds: number;
  timeout_seconds: number;
  attempts: number;
}

export interface Project {
  id: string;
  name: string;
  server: string;
  path: string;
  account: string | null;
  ask_account: boolean;
  branch: string;
  env_files: string[];
  /** Relative to the folder, or full paths. A folder stands for its newest file. */
  logs: string[];
  health: ProjectHealth | null;
  commands: ProjectCommand[];
  restart: string;
  pipeline: ProjectStep[];
}

export interface ProjectProposal {
  stack: string;
  project: Project;
}

export type ProjectRunState = 'waiting' | 'running' | 'done' | 'warned' | 'failed' | 'cancelled';

export interface ProjectRunStep {
  name: string;
  state: ProjectRunState;
  millis: number;
  exit: number | null;
  message: string | null;
}

export interface ProjectRun {
  id: number;
  project: string;
  server: string;
  kind: 'deploy' | 'command' | 'rollback';
  title: string;
  user: string;
  time: number;
  millis: number;
  state: ProjectRunState;
  before: string | null;
  after: string | null;
  steps: ProjectRunStep[];
  has_output: boolean;
}

export interface ProjectHistory {
  runs: ProjectRun[];
  /** The commit a rollback goes to. */
  rollback: string | null;
}

export interface EnvComparison {
  example: string | null;
  missing: string[];
  extra: string[];
}

export interface Overview {
  servers: Server[];
  identities: Identity[];
  git_accounts: GitAccount[];
  git_choices: GitChoice[];
  projects: Project[];
  snippets: Snippet[];
  last_runs: ProjectRun[];
  spikes: Spike[];
  states: Record<string, Status>;
}

export interface ConfigEntry {
  alias: string;
  host: string;
  port: number;
  user: string;
  key_file: string | null;
  jump: string | null;
  duplicate: 'same' | 'address' | null;
}

export interface Activity {
  id: number;
  time: number;
  server: string;
  name: string;
  action: string;
  command: string;
  exit: number | null;
  millis: number;
}

export interface FileEntry {
  name: string;
  kind: 'file' | 'folder' | 'other';
  link: boolean;
  size: number;
  modified: number;
  mode: number;
  owner: string;
  group: string;
}

export interface FileProperties {
  mode: string;
  owner: string;
  group: string;
  size: number;
  accessed: number;
  modified: number;
  links: number;
  inode: number;
  kind: string;
  target: string | null;
  description: string;
}

export interface FileDocument {
  version: string;
  size: number;
  text: string;
  binary: boolean;
  truncated: boolean;
  writable: boolean;
}

export interface FileVersion {
  id: number;
  time: number;
  size: number;
}

export interface FileMatch {
  path: string;
  line: number | null;
  text: string | null;
}

export interface TrashItem {
  id: string;
  origin: string;
  deleted: number;
  folder: boolean;
}

export interface Transfer {
  id: number;
  server: string;
  server_name: string;
  direction: 'upload' | 'download' | 'fetch';
  name: string;
  to: string;
  state: 'waiting' | 'running' | 'done' | 'failed' | 'cancelled';
  bytes: number;
  total: number | null;
  files: number;
  files_total: number;
  skipped: number;
  rate: number;
  verified: 'no' | 'yes' | 'unavailable';
  error: IpcErrorShape | null;
}

export interface ConflictSide {
  size: number;
  modified: number;
}

export interface Conflict {
  id: number;
  transfer: number;
  path: string;
  existing: ConflictSide;
  incoming: ConflictSide;
}

export type Metric = 'cpu' | 'memory' | 'swap' | 'waiting' | 'disk' | 'inodes' | 'killed';

export interface AlertRule {
  metric: Metric;
  on: boolean;
  warn: number;
  critical: number;
  clear: number;
  seconds: number;
}

export interface Mount {
  path: string;
  device: string;
  kind: string;
  size: number;
  used: number;
  available: number;
  percent: number;
  inodes: number;
  inodes_used: number;
  hours_left: number | null;
}

export interface Limit {
  used: number;
  max: number;
}

/** The values of a server at one moment. Bytes, percent, or per second. */
export interface Sample {
  time: number;
  uptime: number;
  cpu: {
    total: number;
    user: number;
    system: number;
    waiting: number;
    steal: number;
    interrupts: number;
    cores: number[];
    running: number;
    blocked: number;
  };
  load: [number, number, number];
  memory: {
    total: number;
    used: number;
    cached: number;
    available: number;
    percent: number;
    swap_total: number;
    swap_used: number;
    swap_percent: number;
    swap_in: number;
    swap_out: number;
    dirty: number;
    committed: number;
  };
  read: number;
  written: number;
  received: number;
  sent: number;
  disks: { name: string; read: number; written: number; busy: number; wait: number }[];
  cards: {
    name: string;
    received: number;
    sent: number;
    errors: number;
    drops: number;
    counted: boolean;
  }[];
  mounts: Mount[];
  /** Share of the last ten seconds in which programs waited for CPU, memory, disks. */
  pressure: [number, number, number] | null;
  killed: number;
  open_files: Limit | null;
  processes: Limit | null;
  connections: Limit | null;
  resent: number;
  refused: number;
  zombies: number;
  stuck: number;
  raids: {
    name: string;
    level: string;
    disks: string;
    healthy: boolean;
    activity: string | null;
  }[];
}

export interface MetricPoint {
  time: number;
  cpu: number;
  memory: number;
  read: number;
  written: number;
  received: number;
  sent: number;
}

export interface MetricHistory {
  points: MetricPoint[];
  sample: Sample | null;
}

export interface Facts {
  addresses: string[];
  users: string[];
  updates: number | null;
  security: number | null;
  reboot: boolean;
  failed_units: string[];
  certificates: { name: string; expires: number }[];
}

export interface Spike {
  id: number;
  server: string;
  metric: Metric;
  subject: string;
  level: 'warn' | 'critical';
  time: number;
  /** null while it goes on; -1 when nobody saw the end. */
  seconds: number | null;
  peak: number;
}

export interface SpikeDetail {
  processes: { pid: number; user: string; cpu: number; memory: number; command: string }[];
  log: string;
}

export interface Process {
  pid: number;
  parent: number;
  name: string;
  command: string;
  user: string;
  state: string;
  cpu: number;
  memory: number;
  memory_percent: number;
  age: number;
  start: number;
  nice: number;
  threads: number;
  own: boolean;
}

export interface ProcessDetail {
  folder: string | null;
  program: string | null;
  open_files: number | null;
  max_open_files: string | null;
  limits: string[];
  service: string | null;
  environment: string[];
}

export interface Port {
  protocol: string;
  address: string;
  port: number;
  listeners: { pid: number; name: string }[];
}

export type CoreEvent =
  | { event: 'status'; server: string; status: Status }
  | { event: 'probe'; server: string; probe: Probe }
  | ({ event: 'question' } & Question)
  | { event: 'question_closed'; id: number }
  | { event: 'servers_changed' }
  | { event: 'transfer'; transfer: Transfer }
  | { event: 'run'; run: ProjectRun }
  | { event: 'spike'; spike: Spike }
  | { event: 'tunnels'; server: string }
  | { event: 'tunnel_failed'; server: string; name: string; error: IpcErrorShape }
  | { event: 'adminer_closed'; id: number }
  | { event: 'conflict'; conflict: Conflict }
  | { event: 'conflict_closed'; id: number };

/** See `docker/read.rs`. */
export interface Container {
  id: string;
  name: string;
  image: string;
  image_id: string;
  created: string;
  state: string;
  health: string | null;
  exit: number;
  out_of_memory: boolean;
  error: string;
  started: string;
  finished: string;
  restarts: number;
  ports: { inside: string; address: string; port: number }[];
  networks: string[];
  mounts: {
    kind: string;
    name: string | null;
    source: string;
    target: string;
    writable: boolean;
  }[];
  stack: string | null;
  service: string | null;
  restart_policy: string;
  /** 0 is no limit. */
  memory_limit: number;
  cpu_limit: number;
}

export interface Stack {
  name: string;
  folder: string;
  files: string[];
  env_files: string[];
  state: 'running' | 'partly' | 'stopped' | 'new';
}

export interface ContainerStats {
  id: string;
  cpu: number;
  memory: number;
  memory_limit: number;
  received: number;
  sent: number;
  read: number;
  written: number;
  processes: number;
}

export interface Image {
  id: string;
  repository: string | null;
  tag: string | null;
  size: number;
  created: string;
}

export interface Volume {
  name: string;
  driver: string;
  folder: string;
  created: string;
  stack: string | null;
}

export interface Network {
  id: string;
  name: string;
  driver: string;
  subnets: string[];
  internal: boolean;
  stack: string | null;
}

export interface DockerUsage {
  kind: string;
  total: number;
  active: number;
  size: number;
  reclaimable: number;
}

/** See `store/tunnel.rs`. */
export type Route =
  | { kind: 'local'; local_port: number; host: string; port: number }
  | { kind: 'remote'; remote_port: number; everywhere: boolean; host: string; port: number }
  | { kind: 'socks'; local_port: number };

export interface Tunnel {
  id: string;
  server: string;
  name: string;
  route: Route;
  auto_start: boolean;
  /** Leads to a web page. */
  web: boolean;
}

export interface TunnelView extends Tunnel {
  saved: boolean;
  running: {
    port: number;
    waiting: boolean;
    connections: number;
    total: number;
    error: IpcErrorShape | null;
  } | null;
}

export type DatabaseEngine = 'mysql' | 'postgres' | 'mongo' | 'redis';

export type DatabaseLogin =
  | { kind: 'password'; username: string; password: string | true | null }
  | { kind: 'container' }
  | { kind: 'system' };

export interface FoundDatabase {
  engine: DatabaseEngine;
  /** Empty for a service of the server. */
  container: string;
  image: string;
  host: string;
  port: number;
}

export interface Database {
  id: string;
  server: string;
  name: string;
  engine: DatabaseEngine;
  container: string;
  host: string;
  port: number;
  login: DatabaseLogin;
}

export interface DatabaseList {
  found: FoundDatabase[];
  /** Why containers could not be looked at. */
  refused: string | null;
  saved: Database[];
  open: { id: number; title: string }[];
}

export interface DatabaseInfo {
  version: string;
  uptime: number;
  connections: number;
  most_connections: number;
  databases: { name: string; bytes: number | null }[];
}

/** See `services/mod.rs`. */
export type ServiceManager = 'systemd' | 'openrc' | 'sysv' | 'supervisor' | 'pm2';
export type ServiceState = 'running' | 'done' | 'stopped' | 'failed' | 'changing' | 'unknown';
export type ServiceAction =
  | 'start'
  | 'stop'
  | 'restart'
  | 'reload'
  | 'enable'
  | 'disable'
  | 'delete'
  | 'reset'
  | 'refresh'
  | 'save';

export interface Service {
  id: string;
  name: string;
  description: string;
  state: ServiceState;
  /** The word of the manager itself. */
  said: string;
  enabled: boolean | null;
  /** Started by something else, so it is neither on nor off. */
  fixed: boolean;
  memory: number | null;
  cpu: number | null;
  restarts: number;
  /** Seconds it has been running. */
  age: number | null;
  pid: number | null;
  logs: string[];
}

export interface ServiceDetail {
  status: string;
  files: { path: string; text: string }[];
}

export interface Timer {
  id: string;
  description: string;
  active: boolean;
  enabled: boolean | null;
  unit: string;
  when: string;
  next: string;
  last: string;
}

export interface LogFile {
  path: string;
  size: number;
  changed: number;
  readable: boolean;
}

/** See `web/mod.rs`. */
export type WebKind = 'nginx' | 'apache' | 'caddy' | 'php' | 'ssh';

export interface WebSite {
  path: string;
  enabled: boolean;
  switchable: boolean;
  names: string[];
  listens: string[];
}

export interface WebServer {
  kind: WebKind;
  version: string;
  sites: WebSite[];
  files: string[];
  certificates: string[];
}

export interface Certificate {
  path: string;
  names: string[];
  issuer: string;
  /** Seconds since 1970. */
  expires: number | null;
  certbot: boolean;
  problem: string;
}

/** See `cron/mod.rs`. */
export interface CronJob {
  line: number;
  schedule: string;
  user: string;
  command: string;
  enabled: boolean;
  words: string;
  next: string[];
}

export interface Crontab {
  text: string;
  jobs: CronJob[];
  now: string;
  zone: string;
  files: { path: string; jobs: CronJob[] }[];
}

/** See `firewall/mod.rs`. */
export type FirewallVerdict = 'allow' | 'deny' | 'reject' | 'limit';

export interface FirewallRule {
  id: string;
  verdict: FirewallVerdict;
  incoming: boolean;
  port: string;
  protocol: string;
  from: string;
  to: string;
  comment: string;
  opens: string[];
}

export interface FirewallStatus {
  tool: 'ufw' | 'firewalld';
  active: boolean;
  default: string;
  rules: FirewallRule[];
  login: { from: string | null; port: number };
  admitted: boolean;
  raw: string;
}

/** See `packages/mod.rs`. */
export interface PackageUpdate {
  name: string;
  from: string;
  to: string;
  security: boolean;
}

export interface Updates {
  manager: string;
  read: number | null;
  packages: PackageUpdate[];
  knows_security: boolean;
  automatic: boolean | null;
  reboot: boolean;
  restarts: string[];
  command: string;
}

/** See `store/snippet.rs`. */
export interface Variable {
  name: string;
  value: string;
}

export interface Snippet {
  id: string;
  name: string;
  script: string;
  description: string;
  /** Only for this server; null for all. */
  server: string | null;
  folder: string;
  root: boolean;
}

/** See `network/mod.rs`. */
export interface NetworkSetup {
  addresses: string[];
  routes: string[];
  resolvers: string[];
}

/** See `disks/mod.rs`. */
export type Waste = 'packages' | 'journal' | 'logs';

export interface Disks {
  mounts: {
    device: string;
    kind: string;
    folder: string;
    size: number;
    used: number;
    options: string;
  }[];
  swap: { name: string; size: number; used: number }[];
  /** Deleted files that a program still has open. */
  held: { pid: number; program: string; path: string; size: number }[];
  devices: string;
  partitions: string;
  /** What is wrong in fstab; null when it could not be tested. */
  fstab: string | null;
}

export interface LargeItem {
  path: string;
  size: number;
  folder: boolean;
}

export interface Largest {
  inside: LargeItem[];
  files: LargeItem[];
  /** Some folders could not be read. */
  hidden: boolean;
}

/** See `users/mod.rs`. */
export interface Account {
  name: string;
  uid: number;
  home: string;
  shell: string;
  groups: string[];
  may_login: boolean;
  /** Only root knows. */
  state: 'open' | 'locked' | 'no_password' | 'expired' | null;
}

export interface UserSession {
  pid: number;
  user: string;
  terminal: string;
  from: string;
  since: number;
  /** The connection of VYRON itself. */
  own: boolean;
}

export interface LoginKey {
  line: string;
  kind: string;
  comment: string;
  options: string;
}

/** See `security/mod.rs`. */
export interface Finding {
  id: string;
  level: 'bad' | 'notice' | 'unknown' | 'good';
  title: string;
  detail: string;
  lines: string[];
}

export interface Jail {
  name: string;
  failed: number;
  total: number;
  banned: string[];
}

/** See `host/mod.rs`. */
export interface HostInfo {
  name: string;
  zone: string;
  zones: string[];
  /** Seconds its clock is ahead of the one of this computer. */
  ahead: number;
  synchronized: boolean | null;
  source: string[];
}

export interface Runtime {
  name: string;
  version: string;
  path: string;
}

/** See `logs/mod.rs`. */
export interface Count {
  name: string;
  count: number;
}

export interface LogSummary {
  total: number;
  other: number;
  first: string;
  last: string;
  statuses: Count[];
  addresses: Count[];
  paths: Count[];
  broken: Count[];
  missing: Count[];
}

/** See `files/replace.rs`. */
export interface ReplacePreview {
  files: {
    path: string;
    version: string;
    count: number;
    changes: { line: number; before: string; after: string }[];
  }[];
  more: boolean;
}

/** See `sync/mod.rs`. */
export interface SyncNames {
  count: number;
  names: string[];
}

export interface SyncPlan {
  new: SyncNames;
  changed: SyncNames;
  extra: SyncNames;
  same: number;
  bytes: number;
  odd: number;
}
