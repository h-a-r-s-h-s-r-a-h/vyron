<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  interface Props extends Omit<HTMLInputAttributes, 'value'> {
    label: string;
    value?: string;
    /** Help text under the field. */
    hint?: string;
    /** Error text under the field; also marks the field as invalid. */
    error?: string;
    /** Use the code font (paths, hosts, commands). */
    mono?: boolean;
    /** Keep the label for screen readers only (for example in a toolbar). */
    hideLabel?: boolean;
  }

  let {
    label,
    value = $bindable(''),
    hint,
    error,
    mono = false,
    hideLabel = false,
    type = 'text',
    class: className,
    ...rest
  }: Props = $props();

  const id = $props.id();
  const noteId = `${id}-note`;
</script>

<div class={['field', className]}>
  <label for={id} class={{ 'visually-hidden': hideLabel }}>{label}</label>
  <input
    {id}
    {type}
    bind:value
    class={{ mono, invalid: Boolean(error) }}
    aria-invalid={error ? true : undefined}
    aria-describedby={error || hint ? noteId : undefined}
    autocomplete="off"
    autocapitalize="off"
    spellcheck="false"
    {...rest}
  />
  {#if error}
    <p id={noteId} class="note error" role="alert">{error}</p>
  {:else if hint}
    <p id={noteId} class="note">{hint}</p>
  {/if}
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
  input {
    height: var(--hit);
    width: 100%;
    padding: 0 var(--s-3);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    background: var(--bg-2);
    color: var(--text-0);
    user-select: text;
    cursor: text;
    transition: border-color var(--dur-1) var(--ease);
  }
  input::placeholder {
    color: var(--text-2);
  }
  input:hover:not(:disabled) {
    border-color: var(--text-2);
  }
  input:focus-visible {
    border-color: var(--focus);
    outline-offset: 0;
  }
  input:disabled {
    opacity: 0.5;
  }
  input.mono {
    font-family: var(--font-mono);
  }
  input.invalid {
    border-color: var(--danger);
  }
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
  .note.error {
    color: var(--danger);
  }
</style>
