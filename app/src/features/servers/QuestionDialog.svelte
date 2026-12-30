<script lang="ts">
  import { Button, Dialog, TextField } from '$lib/design';
  import { appCall, type Question } from '$lib/ipc';
  import { report, servers } from '$lib/stores/servers.svelte';

  interface Props {
    question: Question;
  }

  let { question }: Props = $props();

  let answers = $state<string[]>([]);
  const name = $derived(servers.get(question.server)?.name ?? 'server');

  async function send(values: string[] | null) {
    const { id } = question;
    try {
      await appCall({ do: 'answer', id, answers: values });
    } catch (thrown) {
      report(thrown);
    }
  }
  const submit = () => send(question.prompts.map((_, index) => answers[index] ?? ''));
</script>

<Dialog
  open
  title={question.title === name ? name : `${question.title} (${name})`}
  onclose={() => send(null)}
  width="sm"
>
  <form
    id="question-form"
    onsubmit={(event) => {
      event.preventDefault();
      void submit();
    }}
  >
    {#each question.prompts as prompt, index (index)}
      <TextField
        label={prompt.text}
        type={prompt.echo ? 'text' : 'password'}
        autofocus={index === 0}
        bind:value={() => answers[index] ?? '', (value) => (answers[index] = value)}
      />
    {/each}
  </form>
  {#snippet footer()}
    <Button onclick={() => send(null)}>Cancel</Button>
    <Button type="submit" form="question-form" variant="primary">Continue</Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: grid;
    gap: var(--s-3);
  }
</style>
