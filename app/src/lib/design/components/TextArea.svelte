<script lang="ts">
  import type { HTMLTextareaAttributes } from 'svelte/elements';

  interface Props extends Omit<HTMLTextareaAttributes, 'value'> {
    label: string;
    value?: string;
    hint?: string;
    mono?: boolean;
    hideLabel?: boolean;
  }

  let {
    label,
    value = $bindable(''),
    hint,
    mono = false,
    hideLabel = false,
    rows = 4,
    ...rest
  }: Props = $props();

  const id = $props.id();
</script>

<div class="field">
  <label for={id} class={{ 'visually-hidden': hideLabel }}>{label}</label>
  <textarea
    {id}
    {rows}
    bind:value
    class={{ mono }}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    aria-describedby={hint ? `${id}-note` : undefined}
    {...rest}></textarea>
  {#if hint}<p id="{id}-note" class="note">{hint}</p>{/if}
</div>

<style>
  .field {
    display: grid;
    gap: var(--s-1);
  }
  label {
    color: var(--text-1);
    font-size: var(--fs-12);
    font-weight: 500;
  }
  textarea {
    width: 100%;
    padding: var(--s-2) var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    background: var(--bg-2);
    color: var(--text-0);
    font: inherit;
    line-height: var(--lh-normal);
    resize: vertical;
    user-select: text;
  }
  .mono {
    font-family: var(--font-mono);
    font-size: var(--fs-12);
  }
  textarea::placeholder,
  .note {
    color: var(--text-2);
  }
  .note {
    font-size: var(--fs-12);
  }
</style>
