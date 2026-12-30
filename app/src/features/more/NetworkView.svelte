<script lang="ts">
  import { onDestroy, untrack } from 'svelte';

  import { Button, Select, Skeleton, TextField } from '$lib/design';
  import { type NetworkSetup, serverCall } from '$lib/ipc';
  import { files } from '$lib/stores/files.svelte';
  import type { Run } from '$lib/stores/run.svelte';
  import { report } from '$lib/stores/servers.svelte';

  import ResultPane from '../snippets/ResultPane.svelte';
  import type { PartProps } from './part';

  let { server }: PartProps = $props();

  const TOOLS = [
    { value: 'ping', label: 'Ping' },
    { value: 'port', label: 'Test a port' },
    { value: 'lookup', label: 'Look up a name' },
    { value: 'http', label: 'Ask a web address' },
    { value: 'trace', label: 'Trace the route' },
  ] as const;
  const RECORDS = ['A', 'AAAA', 'CNAME', 'MX', 'NS', 'TXT', 'SOA', 'CAA', 'PTR'].map((value) => ({
    value,
    label: value,
  }));

  let tool = $state<(typeof TOOLS)[number]['value']>('ping');
  let host = $state('');
  let port = $state('443');
  let record = $state('A');
  let result = $state.raw<Run>();
  let setup = $state.raw<NetworkSetup>();

  $effect(() => {
    void untrack(async () => {
      try {
        setup = await serverCall<NetworkSetup>(server.id, 'network', { do: 'look' });
      } catch (thrown) {
        report(thrown);
      }
    });
  });

  const stop = () => {
    if (result?.state === 'running') result.cancel();
    result?.forget();
  };
  onDestroy(stop);

  async function start() {
    const to = host.trim();
    const { Run } = await import('$lib/stores/run.svelte');
    stop();
    result = new Run(server.id, tool, {
      kind: 'network',
      tool,
      ...(tool === 'http' ? { url: /^https?:/i.test(to) ? to : `https://${to}` } : { host: to }),
      ...(tool === 'port' ? { port: Number(port) } : {}),
      ...(tool === 'lookup' ? { record } : {}),
    });
  }
</script>

<form
  onsubmit={(event) => {
    event.preventDefault();
    void start();
  }}
>
  <Select label="Tool" bind:value={tool} options={[...TOOLS]} />
  <div class="wide">
    <TextField
      label={tool === 'http' ? 'Address, asked from the server' : 'Name or address'}
      mono
      placeholder={tool === 'http' ? 'https://example.com/' : 'example.com'}
      bind:value={host}
    />
  </div>
  {#if tool === 'port'}
    <div class="port"><TextField label="Port" inputmode="numeric" bind:value={port} /></div>
  {:else if tool === 'lookup'}
    <Select label="Record" bind:value={record} options={RECORDS} />
  {/if}
  <Button
    variant="primary"
    type="submit"
    disabled={!host.trim() || (tool === 'port' && !/^\d{1,5}$/.test(port))}
  >
    Start
  </Button>
</form>
{#if result}<div class="result">
    {#key result}<ResultPane run={result} />{/key}
  </div>{/if}

{#if !setup}
  <Skeleton rows={6} label="Reading the network settings" />
{:else}
  {#each [['Addresses', setup.addresses], ['Routes', setup.routes], ['Resolvers', setup.resolvers]] as const as [title, lines] (title)}
    <section aria-label={title}>
      <div class="bar">
        <h2>{title}</h2>
        {#if title === 'Resolvers'}
          <Button onclick={() => files.editSystem(server.id, '/etc/hosts')}>
            Edit the hosts file
          </Button>
        {/if}
      </div>
      <pre class="selectable" data-scroll-x>{lines.join('\n') || 'Nothing.'}</pre>
    </section>
  {/each}
{/if}

<style>
  .port {
    width: 96px;
  }
  .result {
    margin-bottom: var(--s-5);
  }
</style>
