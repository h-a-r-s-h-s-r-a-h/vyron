<script lang="ts">
  import { untrack } from 'svelte';

  import { Button, Dialog, Select, TextField } from '$lib/design';
  import { type CronJob, type IpcError, type Server, serverCall, toIpcError } from '$lib/ipc';

  interface Props {
    server: Server;
    job: CronJob | undefined;
    /** The clock of the server. */
    now: string;
    /** Rejecting keeps the dialog open and shows why. */
    onsave: (schedule: string, command: string) => Promise<void>;
    onclose: () => void;
  }

  let { server, job, now, onsave, onclose }: Props = $props();

  const COMMON = [
    { value: '', label: 'Choose…' },
    { value: '*/5 * * * *', label: 'Every 5 minutes' },
    { value: '0 * * * *', label: 'Every hour' },
    { value: '0 3 * * *', label: 'Every night at 03:00' },
    { value: '0 3 * * 0', label: 'Every Sunday at 03:00' },
    { value: '0 3 1 * *', label: 'On the 1st of each month' },
    { value: '@reboot', label: 'When the server starts' },
  ];

  let schedule = $state(untrack(() => job?.schedule ?? '0 3 * * *'));
  let command = $state(untrack(() => job?.command ?? ''));
  let words = $state.raw<{ words: string; next: string[] }>();
  let wrong = $state<string>();
  let failure = $state<IpcError>();
  let busy = $state(false);

  // Said in words while typing.
  $effect(() => {
    const request = { do: 'explain', schedule, now };
    let over = false;
    const timer = setTimeout(() => {
      serverCall<{ words: string; next: string[] }>(server.id, 'cron', request).then(
        (said) => {
          if (over) return;
          words = said;
          wrong = undefined;
        },
        (thrown: unknown) => {
          if (!over) wrong = toIpcError(thrown).message;
        },
      );
    }, 150);
    return () => {
      over = true;
      clearTimeout(timer);
    };
  });

  async function save() {
    busy = true;
    failure = undefined;
    try {
      await onsave(schedule.trim(), command.trim());
      onclose();
    } catch (thrown) {
      failure = toIpcError(thrown);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog open title={job ? 'Change the job' : 'New job'} {onclose}>
  <form
    id="cron-form"
    onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}
  >
    <div class="pair">
      <TextField
        label="Schedule"
        mono
        bind:value={schedule}
        {...wrong ? { error: wrong } : { hint: 'Minute, hour, day, month, day of the week' }}
      />
      <Select
        label="Often used"
        value=""
        options={COMMON}
        onchange={(value) => value && (schedule = value)}
      />
    </div>
    <p class="words" role="status">
      {#if words && !wrong}
        {words.words}.
        {#if words.next.length}Next: {words.next.join(', ')}.{:else if schedule !== '@reboot'}It
          never runs.{/if}
      {/if}
    </p>
    <TextField
      label="Command"
      mono
      bind:value={command}
      hint="Cron knows few variables and only /usr/bin and /bin: write full paths. A % has to be written as \%."
    />
  </form>
  {#if failure}
    <p class="failure" role="alert">{failure.message} {failure.hint ?? ''}</p>
  {/if}
  {#snippet footer()}
    <Button onclick={onclose}>Cancel</Button>
    <Button
      type="submit"
      form="cron-form"
      variant="primary"
      loading={busy}
      disabled={!!wrong || !command.trim()}
    >
      Save
    </Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    gap: var(--s-3);
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--s-4);
  }
  .words {
    min-height: 40px;
    color: var(--text-2);
  }
  .failure {
    margin-top: var(--s-3);
    color: var(--danger);
  }
</style>
