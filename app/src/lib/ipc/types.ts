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
  start_folder: string;
  jump: string | null;
  sudo: Sudo;
  shell: string;
  container_command: string;
  keepalive_seconds: number;
  legacy_algorithms: boolean;
  notes: string;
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

export interface Overview {
  servers: Server[];
  identities: Identity[];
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

export type CoreEvent =
  | { event: 'status'; server: string; status: Status }
  | { event: 'probe'; server: string; probe: Probe }
  | ({ event: 'question' } & Question)
  | { event: 'question_closed'; id: number }
  | { event: 'servers_changed' };
