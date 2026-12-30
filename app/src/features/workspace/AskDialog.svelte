<script lang="ts">
  import { ConfirmDialog } from '$lib/design';
  import type { Server } from '$lib/ipc';
  import { preferences } from '$lib/stores/settings.svelte';

  import type { Question } from './ask';

  interface Props {
    server: Server;
    question: Question | undefined;
    onclose: () => void;
  }

  let { server, question, onclose }: Props = $props();
</script>

<ConfirmDialog
  open={question !== undefined}
  title={question?.title ?? ''}
  message={question?.message ?? ''}
  confirmLabel={question?.confirmLabel ?? ''}
  destructive={question?.destructive ?? false}
  {...question?.option ? { option: question.option } : {}}
  {...question?.name && (question.always || preferences.typedConfirmation(server) !== undefined)
    ? { requireText: question.name }
    : {}}
  onconfirm={(option) => {
    const run = question?.run;
    onclose();
    run?.(option);
  }}
  oncancel={onclose}
/>
