import type { EditorState } from '@codemirror/state';

import { type FileDocument, serverCall, toIpcError, type WebKind } from '$lib/ipc';
import { baseName } from '$lib/paths';

import { report } from './servers.svelte';

/** An open file of the editor. */
export class OpenDocument {
  readonly server: string;
  readonly path: string;
  readonly name: string;
  /** Read and saved with sudo. */
  readonly root: boolean;
  /** As it is on the server. The editor compares with it to know whether there are changes. */
  saved = $state.raw<FileDocument>();
  dirty = $state(false);
  /** Why the program a configuration belongs to does not accept it. */
  refused = $state<string>();
  /** The program that accepted it, but has not read it yet. */
  tested: WebKind | undefined;
  saving = $state(false);
  failure = $state<string>();
  /** There is no such file yet. */
  missing = $state(false);
  /** The content on the server when somebody else changed the file. */
  theirs = $state<FileDocument>();
  maskValues = $state(false);
  /** Line to show when the editor opens. */
  line = $state<number>();
  /** Text, cursor and undo history while the editor is not on screen. */
  editor: { revision: number; state: EditorState } | undefined;
  /** Counts replacements of the whole text from outside the editor. */
  revision = $state(0);
  /** Gives the text exactly as it will be saved. Set by the editor. */
  text: () => string = () => this.saved?.text ?? '';

  constructor(server: string, path: string, root: boolean) {
    this.server = server;
    this.path = path;
    this.root = root;
    this.name = baseName(path);
  }

  get readOnly(): boolean {
    return !this.saved || this.saved.truncated || this.saved.size > 5 * 1024 * 1024;
  }

  get isEnv(): boolean {
    return /(^|\.)env(\.|$)/.test(this.name);
  }

  #read = () =>
    serverCall<FileDocument>(this.server, 'files', {
      do: 'read',
      path: this.path,
      root: this.root,
    });

  /** Reads the file again and forgets local changes. */
  async load(): Promise<void> {
    this.failure = undefined;
    this.missing = false;
    try {
      this.#replace(await this.#read());
    } catch (thrown) {
      const error = toIpcError(thrown);
      this.missing = error.code === 'not_found';
      this.failure = [error.message, error.hint].filter(Boolean).join(' ');
    }
  }

  /** Makes the file, for example an env file that a project needs. */
  async create(): Promise<void> {
    try {
      await serverCall(this.server, 'files', {
        do: 'create_file',
        path: this.path,
        root: this.root,
      });
      await this.load();
    } catch (thrown) {
      report(thrown);
    }
  }

  #replace(document: FileDocument): void {
    this.saved = document;
    this.dirty = false;
    this.theirs = undefined;
    this.revision += 1;
  }

  /** Puts another text into the editor, as a change that can be saved. */
  restore(text: string): void {
    if (!this.saved) return;
    this.pending = text;
    this.revision += 1;
  }
  /** Text the editor shows first instead of the saved one. */
  pending: string | undefined;

  /** Returns whether it was saved. `overwrite` ignores changes made by others. */
  async save(overwrite = false, test = true): Promise<boolean> {
    if (!this.saved || this.readOnly || this.saving) return false;
    this.saving = true;
    this.refused = undefined;
    const text = this.text();
    try {
      const saved = await serverCall<{ version: string; tested: WebKind | null }>(
        this.server,
        'files',
        {
          do: 'write',
          path: this.path,
          text,
          version: overwrite ? null : this.saved.version,
          root: this.root,
          test,
        },
      );
      this.saved = { ...this.saved, text, version: saved.version };
      this.tested = saved.tested ?? undefined;
      this.theirs = undefined;
      // More may have been typed while it was saving.
      this.dirty = this.text() !== text;
      return true;
    } catch (thrown) {
      const error = toIpcError(thrown);
      if (error.code === 'file_changed') await this.#showTheirs();
      else if (error.code === 'test_failed') {
        this.refused = `${error.message} ${error.detail ?? ''}`;
        // Putting the old content back made a new version of it.
        this.saved = { ...this.saved, version: (await this.#read()).version };
      } else report(thrown);
      return false;
    } finally {
      this.saving = false;
    }
  }

  async #showTheirs(): Promise<void> {
    try {
      this.theirs = await this.#read();
    } catch (thrown) {
      report(thrown);
    }
  }

  takeTheirs(): void {
    if (this.theirs) this.#replace(this.theirs);
  }
}
