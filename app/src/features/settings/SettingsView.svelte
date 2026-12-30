<script lang="ts">
  import { Button, Checkbox, Dialog, ErrorState, Skeleton, TextField, toasts } from '$lib/design';
  import {
    type IpcError,
    pickExportFile,
    pickImportFile,
    type Settings,
    settingsGet,
    settingsSet,
    toIpcError,
    vaultExport,
    vaultImport,
    vaultRemovePassword,
    vaultSetPassword,
  } from '$lib/ipc';
  import { session } from '$lib/stores/session.svelte';
  import { preferences } from '$lib/stores/settings.svelte';
  import { ui } from '$lib/stores/ui.svelte';

  import AlertRules from './AlertRules.svelte';
  import PasswordForm from '../vault/PasswordForm.svelte';

  type NumberKey = {
    [Key in keyof Settings]: Settings[Key] extends number ? Key : never;
  }[keyof Settings];

  let settings = $state<Settings>();
  let failure = $state<IpcError>();
  let dialog = $state<'set' | 'change' | 'remove' | 'export' | 'import'>();
  let importPath = '';

  const TITLES = {
    set: 'Set a master password',
    change: 'Change the master password',
    remove: 'Switch off app lock?',
    export: 'Export the configuration',
    import: 'Replace everything with the imported configuration?',
  } as const;

  async function load() {
    try {
      settings = await settingsGet();
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => void load());

  /** Every change is saved at once; a refused value is put back. */
  async function store() {
    if (!settings) return;
    try {
      await settingsSet($state.snapshot(settings));
      await preferences.load();
    } catch (thrown) {
      const error = toIpcError(thrown);
      toasts.error(error.message, error.hint ? { hint: error.hint } : {});
      await load();
    }
  }

  async function startImport() {
    const path = await pickImportFile();
    if (!path) return;
    importPath = path;
    dialog = 'import';
  }

  async function submit(current: string, password: string) {
    if (dialog === 'set' || dialog === 'change') {
      await vaultSetPassword(dialog === 'change' ? current : undefined, password);
      session.appLock = true;
      toasts.ok('Master password saved.');
    } else if (dialog === 'remove') {
      await vaultRemovePassword(current);
      session.appLock = false;
      toasts.ok('App lock is off.');
    } else if (dialog === 'export') {
      const path = await pickExportFile();
      if (!path) return;
      await vaultExport(path, password);
      toasts.ok('Configuration exported.');
    } else if (dialog === 'import') {
      await vaultImport(importPath, current);
      await load();
      toasts.ok('Configuration imported.');
    }
    dialog = undefined;
  }
</script>

{#snippet number(label: string, key: NumberKey, min: number, max: number, unit: string)}
  {#if settings}
    <TextField
      {label}
      type="number"
      {min}
      {max}
      hint="{min} to {max} {unit}"
      value={String(settings[key])}
      onchange={(event: Event & { currentTarget: HTMLInputElement }) => {
        const value = event.currentTarget.valueAsNumber;
        if (settings && Number.isInteger(value)) settings[key] = value;
        void store();
      }}
    />
  {/if}
{/snippet}

<section class="view" aria-labelledby="settings-title">
  <header>
    <h1 id="settings-title">Settings</h1>
    <Button onclick={() => (ui.aboutOpen = true)}>About VYRON</Button>
  </header>
  <div class="body">
    {#if failure}
      <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
    {:else if !settings}
      <Skeleton rows={8} label="Loading settings" />
    {:else}
      <div class="groups">
        <section>
          <h2>App lock</h2>
          {#if session.appLock}
            <p>A master password protects your data. VYRON asks for it on every start.</p>
            <div class="row">
              <Button onclick={() => (dialog = 'change')}>Change password</Button>
              <Button variant="danger" onclick={() => (dialog = 'remove')}>
                Switch off app lock
              </Button>
            </div>
          {:else}
            <p>The key to your data is kept in the system keychain. VYRON opens without asking.</p>
            <div class="row">
              <Button onclick={() => (dialog = 'set')}>Set a master password</Button>
            </div>
          {/if}
          {#if session.appLock}
            {@render number('Lock after', 'auto_lock_minutes', 0, 1440, 'minutes, 0 is never')}
            <Checkbox
              label="Lock when the computer sleeps"
              bind:checked={settings.lock_on_sleep}
              onchange={store}
            />
          {/if}
        </section>

        <section>
          <h2>Terminal</h2>
          <TextField
            label="Font"
            hint="A fixed-width font installed on this computer"
            bind:value={settings.terminal_font}
            onchange={store}
          />
          {@render number('Font size', 'terminal_font_size', 8, 32, 'pixels')}
          {@render number('Scrollback', 'scrollback', 500, 200000, 'lines per terminal')}
          <Checkbox
            label="Show several lines before they are pasted"
            bind:checked={settings.paste_preview}
            onchange={store}
          />
          <Checkbox
            label="Notify when a terminal in the background rings"
            bind:checked={settings.bell_notifications}
            onchange={store}
          />
          <Checkbox
            label="Name the server in notifications"
            bind:checked={settings.notification_names}
            onchange={store}
          />
        </section>

        <section>
          <h2>Editor</h2>
          {@render number('Font size', 'editor_font_size', 8, 32, 'pixels')}
          <Checkbox
            label="Wrap long lines"
            bind:checked={settings.editor_word_wrap}
            onchange={store}
          />
        </section>

        <section>
          <h2>Files and git</h2>
          <Checkbox
            label="Move deleted files to the trash"
            bind:checked={settings.use_trash}
            onchange={store}
          />
          <Checkbox
            label="Ask the git host who a new token belongs to"
            bind:checked={settings.check_git_accounts}
            onchange={store}
          />
          <Checkbox
            label="Rebase when pulling (otherwise fast-forward only)"
            checked={settings.pull_mode === 'rebase'}
            onchange={() => {
              if (!settings) return;
              settings.pull_mode = settings.pull_mode === 'rebase' ? 'fast_forward' : 'rebase';
              void store();
            }}
          />
          <Checkbox
            label="Type the name before destructive actions on every server, not only production"
            checked={settings.confirmations === 'strict'}
            onchange={() => {
              if (!settings) return;
              settings.confirmations = settings.confirmations === 'strict' ? 'standard' : 'strict';
              void store();
            }}
          />
          <Checkbox
            label="Compare checksums after each transfer"
            bind:checked={settings.verify_transfers}
            onchange={store}
          />
          {@render number('Saved output', 'keep_run_output', 1, 500, 'runs per project')}
          <TextField
            label="Leave out of folder transfers"
            hint="Names separated by commas. * and ? stand for any characters."
            value={settings.transfer_exclude.join(', ')}
            onchange={(event) => {
              if (!settings) return;
              settings.transfer_exclude = event.currentTarget.value
                .split(',')
                .map((name) => name.trim())
                .filter(Boolean);
              void store();
            }}
          />
        </section>

        <section>
          <h2>Live data</h2>
          {@render number('Overview updates every', 'metrics_interval', 1, 60, 'seconds')}
          {@render number('Server cards update every', 'fleet_interval', 10, 300, 'seconds')}
        </section>

        <section>
          <h2>Alerts</h2>
          <p>
            VYRON watches the servers it is connected to while its window is open, and tells you
            when one is overloaded. You can mute a server in its own settings.
          </p>
          <AlertRules bind:rules={settings.alerts} onchange={store} />
        </section>

        <section>
          <h2>Backup</h2>
          <p>An export holds everything, secrets included, encrypted with a password you choose.</p>
          <div class="row">
            <Button onclick={() => (dialog = 'export')}>Export</Button>
            <Button onclick={startImport}>Import</Button>
          </div>
        </section>
      </div>
    {/if}
  </div>
</section>

<Dialog
  open={dialog !== undefined}
  title={dialog ? TITLES[dialog] : ''}
  onclose={() => (dialog = undefined)}
  width="sm"
>
  {#if dialog === 'remove'}
    <p class="note">VYRON will open without a password for anyone using your account.</p>
  {:else if dialog === 'import'}
    <p class="note">
      Your current settings and saved data are replaced. Enter the export password.
    </p>
  {/if}
  {#key dialog}
    <PasswordForm
      askCurrent={dialog === 'change' || dialog === 'remove' || dialog === 'import'}
      currentLabel={dialog === 'import' ? 'Export password' : 'Master password'}
      askNew={dialog === 'set' || dialog === 'change' || dialog === 'export'}
      newLabel={dialog === 'export' ? 'Export password' : 'Master password'}
      submitLabel={dialog === 'export'
        ? 'Export'
        : dialog === 'import'
          ? 'Replace everything'
          : dialog === 'remove'
            ? 'Switch off'
            : 'Save password'}
      onsubmit={submit}
      oncancel={() => (dialog = undefined)}
    />
  {/key}
</Dialog>

<style>
  .view {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    height: var(--header-h);
    flex: none;
    padding: 0 var(--s-5);
    border-bottom: var(--border);
  }
  h1 {
    font-size: var(--fs-14);
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .groups {
    max-width: 560px;
    padding: var(--s-2) var(--s-5) var(--s-10);
  }
  .groups > section {
    display: grid;
    gap: var(--s-3);
    padding: var(--s-5) 0;
  }
  .groups > section + section {
    border-top: var(--border);
  }
  h2 {
    font-size: var(--fs-14);
  }
  p {
    color: var(--text-1);
  }
  .note {
    margin-bottom: var(--s-4);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s-2);
  }
</style>
