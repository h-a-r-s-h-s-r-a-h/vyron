<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Dialog, EmptyState, ErrorState, Skeleton, toasts } from '$lib/design';
  import {
    type IpcError,
    serverCall,
    toIpcError,
    type WebKind,
    type WebServer,
    type WebSite,
  } from '$lib/ipc';
  import { files } from '$lib/stores/files.svelte';
  import { report } from '$lib/stores/servers.svelte';
  import { reloadWeb, WEB_NAMES } from '$lib/web';

  import type { PartProps } from './part';

  let { server, mayAct, ask }: PartProps = $props();

  let list = $state.raw<WebServer[]>();
  let failure = $state<IpcError>();
  let busy = $state<string>();
  /** What a program said, in a dialog. */
  let said = $state.raw<{ title: string; text: string }>();

  async function read() {
    try {
      list = await serverCall<WebServer[]>(server.id, 'web', { do: 'list' });
      failure = undefined;
    } catch (thrown) {
      failure = toIpcError(thrown);
    }
  }
  $effect(() => {
    void untrack(read);
  });

  /** A failed test is explained in full, not in a passing message. */
  function explain(thrown: unknown) {
    const error = toIpcError(thrown);
    if (error.code !== 'test_failed') return report(thrown);
    said = {
      title: [error.message, error.hint].filter(Boolean).join(' '),
      text: error.detail ?? '',
    };
  }

  async function work(name: string, action: () => Promise<void>) {
    busy = name;
    try {
      await action();
    } catch (thrown) {
      explain(thrown);
    } finally {
      busy = undefined;
    }
  }
  const test = (kind: WebKind) =>
    work(`test ${kind}`, async () => {
      await serverCall(server.id, 'web', { do: 'test', kind });
      toasts.ok(`The configuration of ${WEB_NAMES[kind]} has no mistakes.`);
    });
  const show = (kind: WebKind) =>
    work(`show ${kind}`, async () => {
      const text = await serverCall<string>(server.id, 'web', { do: 'show', kind });
      said = { title: `Configuration of ${WEB_NAMES[kind]} on ${server.name}`, text };
    });

  const nameOf = (site: WebSite) => site.path.split('/').pop() ?? site.path;
  function toggle(kind: WebKind, site: WebSite) {
    const change = () =>
      work(site.path, async () => {
        await serverCall(server.id, 'web', {
          do: 'switch',
          kind,
          path: site.path,
          on: !site.enabled,
        });
        toasts.ok(`${nameOf(site)} is ${site.enabled ? 'off' : 'on'}.`);
        await read();
      });
    if (!site.enabled) return void change();
    ask({
      title: `Switch ${nameOf(site)} off on ${server.name}?`,
      message: `${site.names.join(', ') || 'This site'} can no longer be reached. The file stays, so it can be switched on again.`,
      confirmLabel: 'Switch off',
      destructive: true,
      name: nameOf(site),
      run: () => void change(),
    });
  }
</script>

{#if failure}
  <ErrorState message={failure.message} hint={failure.hint} detail={failure.detail} />
{:else if !list}
  <Skeleton rows={6} label="Looking for web servers" />
{:else}
  {#each list as web (web.kind)}
    <section aria-label={WEB_NAMES[web.kind]}>
      <div class="bar">
        <h2>{WEB_NAMES[web.kind]} <span class="quiet">{web.version}</span></h2>
        <div class="buttons">
          <Button loading={busy === `show ${web.kind}`} onclick={() => show(web.kind)}>
            Whole configuration
          </Button>
          <Button loading={busy === `test ${web.kind}`} onclick={() => test(web.kind)}>Test</Button>
          <Button
            disabled={!mayAct}
            loading={busy === `reload ${web.kind}`}
            onclick={() =>
              work(`reload ${web.kind}`, async () => {
                await serverCall(server.id, 'web', { do: 'test', kind: web.kind });
                await reloadWeb(server.id, web.kind);
              })}
          >
            Test and reload
          </Button>
        </div>
      </div>
      <ul>
        {#each web.sites as site (site.path)}
          <li class="entry">
            <span class={['dot', { on: site.enabled }]} aria-hidden="true"></span>
            <div class="text">
              <strong>
                {site.names.filter((name) => name !== '_').join(', ') || nameOf(site)}
              </strong>
              <span class="quiet">
                {site.path}{site.listens.length ? `, listens on ${site.listens.join(', ')}` : ''}
              </span>
            </div>
            <span class="quiet">{site.enabled ? 'On' : 'Off'}</span>
            <div class="buttons">
              <Button
                aria-label="Edit {nameOf(site)}"
                onclick={() => files.editSystem(server.id, site.path)}
              >
                Edit
              </Button>
              {#if site.switchable}
                <Button
                  disabled={!mayAct}
                  loading={busy === site.path}
                  aria-label="{site.enabled ? 'Switch off' : 'Switch on'} {nameOf(site)}"
                  onclick={() => toggle(web.kind, site)}
                >
                  {site.enabled ? 'Switch off' : 'Switch on'}
                </Button>
              {/if}
            </div>
          </li>
        {/each}
        {#each web.files as path (path)}
          {#if !web.sites.some((site) => site.path === path)}
            <li class="entry">
              <div class="text"><span>{path}</span></div>
              <Button aria-label="Edit {path}" onclick={() => files.editSystem(server.id, path)}>
                Edit
              </Button>
            </li>
          {/if}
        {/each}
      </ul>
    </section>
  {:else}
    <EmptyState
      message="No web server was found."
      detail="VYRON knows nginx, Apache, Caddy and PHP-FPM."
    />
  {/each}
{/if}

{#if said}
  <Dialog open title={said.title} onclose={() => (said = undefined)} width="lg">
    <pre class="selectable" data-scroll-x>{said.text || 'It says nothing.'}</pre>
    {#snippet footer()}
      <Button variant="primary" onclick={() => (said = undefined)}>Close</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: var(--r-round);
    box-shadow: inset 0 0 0 1.5px var(--text-2);
  }
  .on {
    background: var(--ok);
    box-shadow: none;
  }
</style>
