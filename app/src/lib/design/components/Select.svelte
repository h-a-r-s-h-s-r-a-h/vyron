<script lang="ts" generics="Value extends string">
  interface Props {
    label: string;
    value: Value;
    options: { value: Value; label: string; disabled?: boolean }[];
    hint?: string;
    hideLabel?: boolean;
    disabled?: boolean;
    onchange?: (value: Value) => void;
  }

  let {
    label,
    value = $bindable(),
    options,
    hint,
    hideLabel = false,
    disabled = false,
    onchange,
  }: Props = $props();

  const id = $props.id();
</script>

<div class="field">
  <label for={id} class={{ 'visually-hidden': hideLabel }}>{label}</label>
  <select
    {id}
    {disabled}
    bind:value
    aria-describedby={hint ? `${id}-note` : undefined}
    onchange={() => onchange?.(value)}
  >
    {#each options as option (option.value)}
      <option value={option.value} disabled={option.disabled ?? false}>{option.label}</option>
    {/each}
  </select>
  {#if hint}<p id="{id}-note" class="note">{hint}</p>{/if}
</div>

<style>
  .field {
    display: grid;
    align-content: start;
    gap: var(--s-1);
    min-width: 0;
  }
  label {
    color: var(--text-1);
    font-size: var(--fs-12);
    font-weight: 500;
  }
  select {
    width: 100%;
    height: var(--hit);
    padding: 0 var(--s-2);
    border: 1px solid var(--line-strong);
    border-radius: var(--r-1);
    background: var(--bg-2);
    color: var(--text-0);
    font: inherit;
  }
  select:hover:not(:disabled) {
    border-color: var(--text-2);
  }
  select:disabled {
    opacity: 0.5;
  }
  .note {
    color: var(--text-2);
    font-size: var(--fs-12);
  }
</style>
