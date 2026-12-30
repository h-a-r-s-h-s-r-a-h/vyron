// Which language a file is, by its name. Each one is loaded when a file needs it.
import type { StreamParser } from '@codemirror/language';
import type { Extension } from '@codemirror/state';

type Loader = () => Promise<Extension>;

const legacy = (load: () => Promise<StreamParser<unknown>>): Loader => {
  return async () => {
    const [{ StreamLanguage }, parser] = await Promise.all([
      import('@codemirror/language'),
      load(),
    ]);
    return StreamLanguage.define(parser);
  };
};

const properties = legacy(
  async () => (await import('@codemirror/legacy-modes/mode/properties')).properties,
);
const shell = legacy(async () => (await import('@codemirror/legacy-modes/mode/shell')).shell);
const nginx = legacy(async () => (await import('@codemirror/legacy-modes/mode/nginx')).nginx);
const toml = legacy(async () => (await import('@codemirror/legacy-modes/mode/toml')).toml);
const docker = legacy(
  async () => (await import('@codemirror/legacy-modes/mode/dockerfile')).dockerFile,
);
const script =
  (typescript: boolean, jsx = false): Loader =>
  async () =>
    (await import('@codemirror/lang-javascript')).javascript({ typescript, jsx });
const html: Loader = async () => (await import('@codemirror/lang-html')).html();
const xml: Loader = async () => (await import('@codemirror/lang-xml')).xml();
const css: Loader = async () => (await import('@codemirror/lang-css')).css();
const yaml: Loader = async () => (await import('@codemirror/lang-yaml')).yaml();

const BY_EXTENSION: Record<string, Loader> = {
  js: script(false, true),
  mjs: script(false),
  cjs: script(false),
  jsx: script(false, true),
  ts: script(true),
  mts: script(true),
  tsx: script(true, true),
  json: async () => (await import('@codemirror/lang-json')).json(),
  php: async () => (await import('@codemirror/lang-php')).php(),
  py: async () => (await import('@codemirror/lang-python')).python(),
  go: async () => (await import('@codemirror/lang-go')).go(),
  rs: async () => (await import('@codemirror/lang-rust')).rust(),
  sql: async () => (await import('@codemirror/lang-sql')).sql(),
  md: async () => (await import('@codemirror/lang-markdown')).markdown(),
  html,
  htm: html,
  vue: html,
  svelte: html,
  xml,
  svg: xml,
  css,
  scss: css,
  yml: yaml,
  yaml,
  toml,
  ini: properties,
  cfg: properties,
  conf: properties,
  cnf: properties,
  properties,
  service: properties,
  timer: properties,
  sh: shell,
  bash: shell,
  zsh: shell,
  // The mode for Apache does not exist; its files read well as key and value.
  htaccess: properties,
};

/** The language of a file, or undefined for plain text. */
export function languageOf(path: string): Loader | undefined {
  const name = path.slice(path.lastIndexOf('/') + 1).toLowerCase();
  if (/(^|\.)env(\.|$)/.test(name)) return properties;
  if (/^(dockerfile|containerfile)|\.dockerfile$/.test(name)) return docker;
  if (/nginx/.test(path) && !name.endsWith('.json')) return nginx;
  if (/^(\.bashrc|\.profile|\.bash_profile|\.zshrc|\.bash_aliases)$/.test(name)) return shell;
  const dot = name.lastIndexOf('.');
  return dot < 0 ? undefined : BY_EXTENSION[name.slice(dot + 1)];
}
